import { useCallback, useRef, useState } from "react";
import type { Dispatch, MutableRefObject, SetStateAction } from "react";
import { studioApi } from "../../services/studioApi";
import type {
  LiveCoverAdvice,
  LiveCoverHistoryItem,
  LiveProfileState,
  User,
} from "../../types/studio";
import type { TopNoticeTone } from "../../types/topNotice";
import { prepareLiveCoverUpload } from "../../utils/coverUpload";
import { resolveBackendMessage, t, tf, type LocaleSetting } from "../../utils/i18n";
import { normalizeCoverValue } from "./controllerHelpers";

export type PendingCoverUpload = {
  dataUrl: string;
  fileName: string;
  mimeType: string;
  filePath?: string;
};

type UseLiveCoverControllerParams = {
  localeSetting: LocaleSetting;
  append: (line: string) => void;
  pushTopNotice: (payload: { text: string; tone: TopNoticeTone }) => void;
  activeUidRef: MutableRefObject<string | null>;
  currentUserRef: MutableRefObject<User | null>;
  profileState: LiveProfileState;
  setCurrentUser: Dispatch<SetStateAction<User | null>>;
  setProfileState: Dispatch<SetStateAction<LiveProfileState>>;
  applyProfileState: (nextState?: LiveProfileState | null) => void;
};

export function useLiveCoverController({
  localeSetting,
  append,
  pushTopNotice,
  activeUidRef,
  currentUserRef,
  profileState,
  setCurrentUser,
  setProfileState,
  applyProfileState,
}: UseLiveCoverControllerParams) {
  const [cover, setCover] = useState("");
  const [coverRenderSrc, setCoverRenderSrc] = useState("");
  const [pendingCoverUpload, setPendingCoverUpload] = useState<PendingCoverUpload | null>(null);
  const [coverHistory, setCoverHistory] = useState<LiveCoverHistoryItem[]>([]);
  const [coverAdvice, setCoverAdvice] = useState<LiveCoverAdvice | null>(null);
  const [coverHistoryLoading, setCoverHistoryLoading] = useState(false);
  const [coverAdviceLoading, setCoverAdviceLoading] = useState(false);

  const coverDirtyRef = useRef(false);
  const coverDraftVersionRef = useRef(0);

  const resolvePersistedCoverUrl = useCallback((value?: string | null) => {
    const normalized = normalizeCoverValue(value);
    return normalized.startsWith("data:") ? "" : normalized;
  }, []);

  const applyCoverFromUser = useCallback((user: User, forceCover = false) => {
    if (!forceCover && coverDirtyRef.current) {
      return;
    }
    const lastCover = normalizeCoverValue(user.last_cover || "");
    const lastAsset = normalizeCoverValue(user.last_cover_asset || "");
    setCover(lastCover);
    setCoverRenderSrc(lastAsset);
    setPendingCoverUpload(null);
    if (!lastAsset && lastCover && !lastCover.startsWith("data:")) {
      void studioApi.getCoverDataUrl(lastCover).then((res) => {
        if (res.code === 0 && res.data?.data_url) {
          setCoverRenderSrc(normalizeCoverValue(res.data.data_url));
        }
      });
    }
  }, []);

  const resetCoverState = useCallback(() => {
    setCoverHistory([]);
    setCoverAdvice(null);
    setPendingCoverUpload(null);
    setCover("");
    setCoverRenderSrc("");
  }, []);

  const refreshLiveCoverHistory = useCallback(async () => {
    const requestUid = activeUidRef.current;
    if (!requestUid) {
      setCoverHistory([]);
      return;
    }
    setCoverHistoryLoading(true);
    try {
      const res = await studioApi.getLiveCoverHistory();
      if (requestUid !== activeUidRef.current) {
        return;
      }
      if (res.code === 0 && res.data) {
        setCoverHistory(res.data.history || []);
        return;
      }
      append(
        tf(localeSetting, "ui.ctrl.cover_history_load_failed", {
          msg: resolveBackendMessage(res.msg || t(localeSetting, "ui.ctrl.api_error"), localeSetting),
        }),
      );
    } catch (error) {
      if (requestUid !== activeUidRef.current) {
        return;
      }
      append(
        tf(localeSetting, "ui.ctrl.cover_history_load_failed", {
          msg: resolveBackendMessage(String(error), localeSetting),
        }),
      );
    } finally {
      if (requestUid === activeUidRef.current) {
        setCoverHistoryLoading(false);
      }
    }
  }, [activeUidRef, append, localeSetting]);

  const refreshLiveCoverAdvice = useCallback(
    async (coverUrl?: string | null) => {
      const requestUid = activeUidRef.current;
      const targetCover =
        resolvePersistedCoverUrl(coverUrl) ||
        resolvePersistedCoverUrl(currentUserRef.current?.last_cover) ||
        resolvePersistedCoverUrl(profileState.cover.effective) ||
        resolvePersistedCoverUrl(profileState.cover.submitted) ||
        resolvePersistedCoverUrl(cover);
      if (!requestUid || !targetCover) {
        setCoverAdvice(null);
        return;
      }

      setCoverAdviceLoading(true);
      try {
        const res = await studioApi.getLiveCoverAdvice(targetCover);
        if (requestUid !== activeUidRef.current) {
          return;
        }
        if (res.code === 0) {
          setCoverAdvice(res.data || null);
          return;
        }
        setCoverAdvice(null);
        append(
          tf(localeSetting, "ui.ctrl.cover_advice_load_failed", {
            msg: resolveBackendMessage(res.msg || t(localeSetting, "ui.ctrl.api_error"), localeSetting),
          }),
        );
      } catch (error) {
        if (requestUid !== activeUidRef.current) {
          return;
        }
        setCoverAdvice(null);
        append(
          tf(localeSetting, "ui.ctrl.cover_advice_load_failed", {
            msg: resolveBackendMessage(String(error), localeSetting),
          }),
        );
      } finally {
        if (requestUid === activeUidRef.current) {
          setCoverAdviceLoading(false);
        }
      }
    },
    [
      activeUidRef,
      append,
      cover,
      currentUserRef,
      localeSetting,
      profileState.cover.effective,
      profileState.cover.submitted,
      resolvePersistedCoverUrl,
    ],
  );

  const selectHistoryCover = useCallback(async (coverUrl: string, assetUrl?: string) => {
    coverDirtyRef.current = true;
    coverDraftVersionRef.current += 1;
    setPendingCoverUpload(null);
    setCover(coverUrl);
    const initialAsset = normalizeCoverValue(assetUrl || "");
    setCoverRenderSrc(initialAsset);
    if (!initialAsset && coverUrl) {
      const res = await studioApi.getCoverDataUrl(coverUrl);
      if (res.code === 0 && res.data?.data_url) {
        setCoverRenderSrc(normalizeCoverValue(res.data.data_url));
      }
    }
  }, []);

  const selectCoverFile = useCallback(
    async (file: File | null) => {
      if (!file) {
        return;
      }
      const isImageFile =
        file.type.startsWith("image/") ||
        /\.(jpe?g|png|webp|gif|bmp|avif)$/i.test(file.name);
      if (!isImageFile) {
        const message = t(localeSetting, "ui.ctrl.cover_invalid_file");
        append(message);
        pushTopNotice({ text: message, tone: "error" });
        return;
      }
      try {
        const filePath = (file as File & { path?: string }).path || undefined;
        const prepared = await prepareLiveCoverUpload(file);
        coverDirtyRef.current = true;
        coverDraftVersionRef.current += 1;
        setPendingCoverUpload({
          dataUrl: prepared.dataUrl,
          fileName: prepared.fileName,
          mimeType: prepared.mimeType,
          filePath,
        });
        setCover(prepared.dataUrl);
        setCoverRenderSrc(prepared.dataUrl);
        setCoverAdvice(null);
      } catch {
        const message = t(localeSetting, "ui.ctrl.cover_read_failed");
        append(message);
        pushTopNotice({ text: message, tone: "error" });
      }
    },
    [append, localeSetting, pushTopNotice],
  );

  const submitCover = useCallback(async () => {
    const requestUid = activeUidRef.current;
    const remoteCover = resolvePersistedCoverUrl(cover);
    const uploadPayload = pendingCoverUpload;
    if (!requestUid) {
      return;
    }
    if (!remoteCover && !uploadPayload) {
      const message = t(localeSetting, "ui.ctrl.cover_missing");
      append(message);
      pushTopNotice({ text: message, tone: "error" });
      return;
    }

    setProfileState((prev) => ({
      ...prev,
      cover: {
        ...prev.cover,
        transport: "saving",
        message: "",
      },
    }));

    try {
      let nextCover = remoteCover;
      if (uploadPayload) {
        const uploadRes = uploadPayload.filePath
          ? await studioApi.uploadLiveCoverFile(uploadPayload.filePath)
          : await studioApi.uploadLiveCover(
              uploadPayload.dataUrl,
              uploadPayload.fileName,
              uploadPayload.mimeType,
            );
        if (requestUid !== activeUidRef.current) {
          return;
        }
        if (uploadRes.code !== 0 || !uploadRes.data?.location) {
          throw new Error(uploadRes.msg || t(localeSetting, "ui.ctrl.cover_upload_failed_default"));
        }
        nextCover = uploadRes.data.location;
      }

      const res = await studioApi.updateLiveCover(nextCover);
      if (requestUid !== activeUidRef.current) {
        return;
      }
      if (res.code !== 0) {
        throw new Error(res.msg || t(localeSetting, "ui.ctrl.cover_apply_failed_default"));
      }

      const persistedCover = normalizeCoverValue(res.data?.cover || nextCover);
      const persistedCoverAsset = normalizeCoverValue(res.data?.cover_asset_url || "");
      coverDirtyRef.current = false;
      setPendingCoverUpload(null);
      setCover(persistedCover);
      setCoverRenderSrc((current) => persistedCoverAsset || current);
      setCurrentUser((prev) =>
        prev
          ? {
              ...prev,
              last_cover: persistedCover,
              last_cover_asset: persistedCoverAsset || prev.last_cover_asset,
              live_profile_state: res.data?.profile_state || prev.live_profile_state,
            }
          : prev,
      );
      if (res.data?.profile_state) {
        applyProfileState(res.data.profile_state);
      }
      await refreshLiveCoverHistory();
      await refreshLiveCoverAdvice(persistedCover);
      const message = t(localeSetting, "ui.ctrl.cover_apply_ok");
      append(message);
      pushTopNotice({ text: message, tone: "success" });
    } catch (error) {
      if (requestUid !== activeUidRef.current) {
        return;
      }
      const message = resolveBackendMessage(String(error), localeSetting);
      setProfileState((prev) => ({
        ...prev,
        cover: {
          ...prev.cover,
          transport: "failed",
          message,
        },
      }));
      const line = tf(localeSetting, "ui.ctrl.cover_apply_failed", { msg: message });
      append(line);
      pushTopNotice({ text: line, tone: "error" });
    }
  }, [
    activeUidRef,
    append,
    applyProfileState,
    cover,
    localeSetting,
    pendingCoverUpload,
    pushTopNotice,
    refreshLiveCoverAdvice,
    refreshLiveCoverHistory,
    resolvePersistedCoverUrl,
    setCurrentUser,
    setProfileState,
  ]);

  return {
    state: {
      cover,
      coverRenderSrc,
      pendingCoverUpload,
      coverHistory,
      coverAdvice,
      coverHistoryLoading,
      coverAdviceLoading,
    },
    refs: {
      coverDirtyRef,
      coverDraftVersionRef,
    },
    actions: {
      setCover,
      applyCoverFromUser,
      resetCoverState,
      refreshLiveCoverHistory,
      refreshLiveCoverAdvice,
      selectHistoryCover,
      selectCoverFile,
      submitCover,
    },
  };
}
