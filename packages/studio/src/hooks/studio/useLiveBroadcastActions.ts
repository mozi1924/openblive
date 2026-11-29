import { useCallback, useRef, useState } from "react";
import type { Dispatch, FormEvent, MutableRefObject, SetStateAction } from "react";
import { studioApi } from "../../services/studioApi";
import type { ConfirmRequestPayload } from "../../types/confirm";
import type { ActiveTab, DanmuMsg, Session, StreamInfo, User } from "../../types/studio";
import { createLiveEmoticonIndex, createSelfDanmuMessage } from "../../utils/danmu";
import { resolveBackendMessage, t, tf, type LocaleSetting } from "../../utils/i18n";
import type { AppLogFn } from "../../utils/appLog";
import { clearLiveStreamInfoCache, saveLiveStreamInfoCache } from "../../utils/liveStreamCache";
import type { RecentArea, StartLiveSource } from "./controllerHelpers";

type UseLiveBroadcastActionsParams = {
  localeSetting: LocaleSetting;
  append: AppLogFn;
  activeUidRef: MutableRefObject<string | null>;
  requestConfirm: (payload: ConfirmRequestPayload) => Promise<boolean>;
  requestAlert: (payload: ConfirmRequestPayload) => Promise<void>;
  revealMainWindowForAction: () => Promise<void>;
  hasUnsavedChanges: boolean;
  unsavedItems: string[];
  danmuText: string;
  currentUser: User | null;
  liveEmoticonMap: ReturnType<typeof createLiveEmoticonIndex>;
  setActiveTab: Dispatch<SetStateAction<ActiveTab>>;
  setShowFaceModal: Dispatch<SetStateAction<boolean>>;
  setFaceQr: Dispatch<SetStateAction<string>>;
  setFaceQrContent: Dispatch<SetStateAction<string>>;
  setRtmp: Dispatch<SetStateAction<StreamInfo | null>>;
  setSession: Dispatch<SetStateAction<Session | null>>;
  setRecentAreas: Dispatch<SetStateAction<RecentArea[]>>;
  setDanmuListening: Dispatch<SetStateAction<boolean>>;
  setDanmus: Dispatch<SetStateAction<DanmuMsg[]>>;
  setDanmuText: Dispatch<SetStateAction<string>>;
  refreshSession: () => Promise<void>;
  syncTrayMenu: () => Promise<void>;
  loadLinkageStatus: () => Promise<void>;
  pendingLiveFlowHintSkipRef: MutableRefObject<"start" | "stop" | null>;
};

/**
 * Manages broadcast lifecycle (start/stop live, face-auth QR) and danmu monitor/send actions.
 */
export function useLiveBroadcastActions({
  localeSetting,
  append,
  activeUidRef,
  requestConfirm,
  requestAlert,
  revealMainWindowForAction,
  hasUnsavedChanges,
  unsavedItems,
  danmuText,
  currentUser,
  liveEmoticonMap,
  setActiveTab,
  setShowFaceModal,
  setFaceQr,
  setFaceQrContent,
  setRtmp,
  setSession,
  setRecentAreas,
  setDanmuListening,
  setDanmus,
  setDanmuText,
  refreshSession,
  syncTrayMenu,
  loadLinkageStatus,
  pendingLiveFlowHintSkipRef,
}: UseLiveBroadcastActionsParams) {
  const liveFlowInFlightRef = useRef<"start" | "stop" | null>(null);
  const [liveFlowPending, setLiveFlowPending] = useState<"start" | "stop" | null>(null);

  const resolveFaceQrImage = useCallback(async (qr: string) => {
    const content = qr.trim();
    if (!content) {
      return {
        content: "",
        imageSrc: "",
      };
    }
    try {
      const res = await studioApi.renderQrcode(content, 220, 2);
      if (res.code === 0 && res.data) {
        return {
          content: res.data.content || content,
          imageSrc: res.data.image_src || "",
        };
      }
    } catch {
      // no-op
    }
    return {
      content,
      imageSrc: "",
    };
  }, []);

  const startLive = useCallback(async (source: StartLiveSource = "manual") => {
    if (liveFlowInFlightRef.current !== null) {
      return;
    }
    const requestUid = activeUidRef.current;
    if (source === "tray") {
      setActiveTab("stream");
      await revealMainWindowForAction();
    }
    if (source !== "face_retry") {
      const confirmed = await requestConfirm({
        title: t(localeSetting, "ui.stream.start"),
        description: t(localeSetting, "ui.stream.confirm.start"),
        confirmText: t(localeSetting, "ui.stream.start"),
        tone: "primary",
      });
      if (!confirmed) {
        return;
      }
    }
    if (hasUnsavedChanges) {
      const warning = tf(localeSetting, "ui.ctrl.unsaved_warning", { items: unsavedItems.join("、") });
      append(warning, "warn", { notify: false });
      setActiveTab("stream");
      if (source === "tray") {
        await revealMainWindowForAction();
      }
      await requestAlert({
        title: t(localeSetting, "ui.profile.unsaved"),
        description: warning,
        confirmText: t(localeSetting, "ui.confirm.ok"),
        tone: "danger",
      });
      return;
    }

    liveFlowInFlightRef.current = "start";
    setLiveFlowPending("start");
    pendingLiveFlowHintSkipRef.current = "start";
    try {
      const res = await studioApi.startLiveFlow();
      if (requestUid !== activeUidRef.current) {
        return;
      }
      if (res.code === 0) {
        const flow = res.data;
        const streamInfo = flow?.stream_info || null;
        setRtmp(streamInfo);
        saveLiveStreamInfoCache(activeUidRef.current, streamInfo);
        setRecentAreas(flow?.recent_areas || []);
        append(t(localeSetting, "ui.ctrl.start_live_ok"), "success");
        if (streamInfo?.srt_fallback_used) {
          append(t(localeSetting, "ui.ctrl.srt_fallback_rtmp"), "warn");
        }
        const detectedProtocols = Array.from(
          new Set(
            (streamInfo?.endpoints || [])
              .map((ep) => ep.protocol.trim().toUpperCase())
              .filter(Boolean),
          ),
        );
        const primaryProtocol = (
          streamInfo?.primary_protocol ||
          detectedProtocols[0] ||
          ""
        )
          .trim()
          .toUpperCase();
        if (primaryProtocol || detectedProtocols.length > 0) {
          append(
            tf(localeSetting, "ui.ctrl.stream_protocols_detected", {
              primary: primaryProtocol || "-",
              protocols: detectedProtocols.join(", ") || primaryProtocol || "-",
            }),
            "info",
            { notify: false },
          );
        }
        const danmuStarted = Boolean(flow?.danmu_monitor_started);
        const danmuMsg = resolveBackendMessage(flow?.danmu_monitor_msg || "", localeSetting);
        if (danmuStarted) {
          setDanmuListening(true);
          append(t(localeSetting, "ui.ctrl.danmu_monitor_started"), "info");
        } else {
          if (flow?.danmu_monitor_msg === "i18n.live.danmu_monitor_already_running") {
            setDanmuListening(true);
            append(t(localeSetting, "ui.ctrl.danmu_monitor_started"), "info");
          } else if (danmuMsg) {
            append(tf(localeSetting, "ui.ctrl.danmu_monitor_failed", { msg: danmuMsg }), "warn");
          }
        }
        if (flow?.session) {
          setSession(flow.session);
          void Promise.all([syncTrayMenu(), loadLinkageStatus()]);
        } else {
          await Promise.all([refreshSession(), loadLinkageStatus()]);
        }
        return;
      }

      if (res.code === 60024 || res.code === 60043) {
        setActiveTab("stream");
        if (source === "tray") {
          await revealMainWindowForAction();
        }
        const qrPayload = await resolveFaceQrImage(res.qr || "");
        setFaceQrContent(qrPayload.content);
        setFaceQr(qrPayload.imageSrc);
        setShowFaceModal(true);
        if (!qrPayload.content) {
          append(t(localeSetting, "ui.ctrl.face_qr_missing"), "error");
          return;
        }
        if (!qrPayload.imageSrc) {
          append(t(localeSetting, "ui.ctrl.face_qr_render_failed"), "error");
        }
        append(t(localeSetting, "ui.ctrl.face_required"), "warn", { notify: false });
        return;
      }

      append(
        tf(localeSetting, "ui.ctrl.start_live_failed", {
          msg: resolveBackendMessage(res.msg, localeSetting),
        }),
        "error",
      );
      await refreshSession();
      await loadLinkageStatus();
    } catch (error) {
      append(
        tf(localeSetting, "ui.ctrl.start_live_failed", {
          msg: resolveBackendMessage(String(error), localeSetting),
        }),
        "error",
      );
      setRtmp(null);
      await refreshSession();
      await loadLinkageStatus();
    } finally {
      pendingLiveFlowHintSkipRef.current = null;
      liveFlowInFlightRef.current = null;
      setLiveFlowPending(null);
    }
  }, [
    activeUidRef,
    append,
    hasUnsavedChanges,
    loadLinkageStatus,
    localeSetting,
    pendingLiveFlowHintSkipRef,
    refreshSession,
    requestAlert,
    requestConfirm,
    resolveFaceQrImage,
    revealMainWindowForAction,
    setActiveTab,
    setDanmuListening,
    setFaceQr,
    setFaceQrContent,
    setRecentAreas,
    setRtmp,
    setSession,
    setShowFaceModal,
    syncTrayMenu,
    unsavedItems,
  ]);

  const stopLive = useCallback(async (source: "manual" | "tray" = "manual") => {
    if (liveFlowInFlightRef.current !== null) {
      return;
    }
    const requestUid = activeUidRef.current;
    if (source === "tray") {
      setActiveTab("stream");
      await revealMainWindowForAction();
    }
    const confirmed = await requestConfirm({
      title: t(localeSetting, "ui.stream.stop"),
      description: t(localeSetting, "ui.stream.confirm.stop"),
      confirmText: t(localeSetting, "ui.stream.stop"),
      tone: "danger",
    });
    if (!confirmed) {
      return;
    }
    liveFlowInFlightRef.current = "stop";
    setLiveFlowPending("stop");
    pendingLiveFlowHintSkipRef.current = "stop";
    try {
      const res = await studioApi.stopLiveFlow();
      if (requestUid !== activeUidRef.current) {
        return;
      }
      const sessionConsistent = res.data?.session_consistent ?? true;
      if (res.code === 0) {
        if (sessionConsistent) {
          append(t(localeSetting, "ui.ctrl.stop_live_ok"), "success");
        } else {
          append(t(localeSetting, "ui.ctrl.stop_live_session_mismatch"), "warn");
        }
      } else {
        append(
          tf(localeSetting, "ui.ctrl.stop_live_failed", {
            msg: resolveBackendMessage(res.msg, localeSetting),
          }),
          "error",
        );
      }
      if (res.code === 0 && sessionConsistent) {
        setRtmp(null);
      }
      if (res.code === 0) {
        clearLiveStreamInfoCache();
        if (res.data?.session) {
          setSession(res.data.session);
          void Promise.all([syncTrayMenu(), loadLinkageStatus()]);
        } else {
          await Promise.all([refreshSession(), loadLinkageStatus()]);
        }
        return;
      }
      setRtmp(null);
      await Promise.all([refreshSession(), loadLinkageStatus()]);
    } catch (error) {
      append(
        tf(localeSetting, "ui.ctrl.stop_live_failed", {
          msg: resolveBackendMessage(String(error), localeSetting),
        }),
        "error",
      );
      setRtmp(null);
      await Promise.all([refreshSession(), loadLinkageStatus()]);
    } finally {
      pendingLiveFlowHintSkipRef.current = null;
      liveFlowInFlightRef.current = null;
      setLiveFlowPending(null);
    }
  }, [
    activeUidRef,
    append,
    loadLinkageStatus,
    localeSetting,
    pendingLiveFlowHintSkipRef,
    refreshSession,
    requestConfirm,
    revealMainWindowForAction,
    setActiveTab,
    setDanmuListening,
    setRtmp,
    setSession,
    syncTrayMenu,
  ]);

  const startDanmu = useCallback(async () => {
    const res = await studioApi.startDanmuMonitor();
    if (res.code === 0) {
      setDanmuListening(true);
      append(t(localeSetting, "ui.ctrl.danmu_monitor_started"), "success");
    } else {
      append(
        tf(localeSetting, "ui.ctrl.danmu_monitor_failed", {
          msg: resolveBackendMessage(res.msg, localeSetting),
        }),
        "error",
      );
    }
  }, [append, localeSetting, setDanmuListening]);

  const stopDanmu = useCallback(async () => {
    await studioApi.stopDanmuMonitor();
    setDanmuListening(false);
    append(t(localeSetting, "ui.ctrl.danmu_monitor_stopped"), "info");
  }, [append, localeSetting, setDanmuListening]);

  const sendDanmu = useCallback(async () => {
    const text = danmuText.trim();
    if (!text) {
      return;
    }

    const optimisticMsg = createSelfDanmuMessage(
      text,
      currentUser?.uname || t(localeSetting, "ui.ctrl.me"),
      liveEmoticonMap,
      currentUser?.uid
        ? {
            sender_uid: Number(currentUser.uid),
            sender_role: "anchor",
            sender_face: currentUser.face,
          }
        : undefined,
      "sending",
    );

    setDanmuText("");
    setDanmus((prev) => [optimisticMsg, ...prev]);
    append(tf(localeSetting, "ui.ctrl.danmu_send", { text }), "info");

    try {
      const res = await studioApi.sendDanmu(text);
      if (res.code === 0) {
        setDanmus((prev) =>
          prev.map((msg) => (msg.id === optimisticMsg.id ? { ...msg, status: "success" } : msg)),
        );
      } else {
        const errorMsg = resolveBackendMessage(res.msg, localeSetting);
        append(tf(localeSetting, "ui.ctrl.send_failed", { msg: errorMsg }), "error");
        setDanmus((prev) =>
          prev.map((msg) =>
            msg.id === optimisticMsg.id
              ? {
                  ...msg,
                  optimistic: false,
                  send_failed: true,
                  status: "failed",
                  error_msg: errorMsg,
                }
              : msg,
          ),
        );
      }
    } catch (error) {
      const errorMsg = resolveBackendMessage(String(error), localeSetting);
      append(tf(localeSetting, "ui.ctrl.send_failed", { msg: errorMsg }), "error");
      setDanmus((prev) =>
        prev.map((msg) =>
          msg.id === optimisticMsg.id
            ? {
                ...msg,
                optimistic: false,
                send_failed: true,
                status: "failed",
                error_msg: errorMsg,
              }
            : msg,
        ),
      );
    }
  }, [append, currentUser, danmuText, liveEmoticonMap, localeSetting, setDanmuText, setDanmus]);

  const submitDanmu = useCallback(
    async (event: FormEvent) => {
      event.preventDefault();
      await sendDanmu();
    },
    [sendDanmu],
  );

  return {
    state: {
      liveFlowPending,
    },
    actions: {
      startLive,
      stopLive,
      startDanmu,
      stopDanmu,
      sendDanmu,
      submitDanmu,
    },
  };
}
