import { useCallback, useEffect, useRef, useState } from "react";
import { useAppShell } from "../contexts/AppShellContext";
import { useConfirmDialog } from "../contexts/ConfirmDialogContext";
import { useTopNotice } from "../contexts/TopNoticeContext";
import { studioApi } from "../services/studioApi";
import type {
  DanmuMsg,
  LiveProfileState,
  Session,
  StreamInfo,
  User,
} from "../types/studio";
import { t, tf } from "../utils/i18n";
import {
  formatAppLogPayload,
  resolveNoticeToneForLogLevel,
  type AppLogFn,
  type AppLogLevel,
  type AppLogOptions,
} from "../utils/appLog";
import { resolveSessionLiveState } from "../utils/liveStatus";
import { clearLiveStreamInfoCache, readLiveStreamInfoCache } from "../utils/liveStreamCache";
import {
  defaultProfileState,
  normalizeProfileState,
  tagsToKey,
  type RecentArea,
} from "./studio/controllerHelpers";
import { useAccountController } from "./studio/useAccountController";
import { useAppConfigController } from "./studio/useAppConfigController";
import { useDanmuMessageFeed } from "./studio/useDanmuMessageFeed";
import { useLiveBroadcastActions } from "./studio/useLiveBroadcastActions";
import { useLiveCoverController } from "./studio/useLiveCoverController";
import { useLiveEmoticons } from "./studio/useLiveEmoticons";
import { useLiveProfileActions } from "./studio/useLiveProfileActions";
import { useLiveRoomMetaController } from "./studio/useLiveRoomMetaController";
import { useStudioControllerEffects } from "./studio/useStudioControllerEffects";
import { useWindowDrag } from "./useWindowDrag";

export function useStudioController() {
  const {
    activeTab,
    setActiveTab,
    showLogs,
    toggleLogs,
    closeLogs,
    revealMainWindowForAction,
  } = useAppShell();
  const { pushTopNotice } = useTopNotice();
  const { requestConfirm, requestAlert } = useConfirmDialog();

  const [qrcode, setQrcode] = useState("");
  const [qrcodeKey, setQrcodeKey] = useState("");
  const [qrLoginExpiresAt, setQrLoginExpiresAt] = useState<number | null>(null);
  const [qrLoginRemainingSeconds, setQrLoginRemainingSeconds] = useState(0);
  const [qrLoginTimedOut, setQrLoginTimedOut] = useState(false);
  const [session, setSession] = useState<Session | null>(null);
  const [currentUser, setCurrentUser] = useState<User | null>(null);
  const [accounts, setAccounts] = useState<User[]>([]);

  const [title, setTitle] = useState(t("auto", "ui.ctrl.default_title"));
  const [tags, setTags] = useState<string[]>([]);
  const [tagAuditStatusMap, setTagAuditStatusMap] = useState<Record<string, number>>({});
  const [tagInput, setTagInput] = useState("");
  const [rtmp, setRtmp] = useState<StreamInfo | null>(null);

  const [danmuText, setDanmuText] = useState("");
  const [danmuListening, setDanmuListening] = useState(false);
  const [logs, setLogs] = useState<string[]>([]);

  const [faceQr, setFaceQr] = useState("");
  const [faceQrContent, setFaceQrContent] = useState("");
  const [showFaceModal, setShowFaceModal] = useState(false);
  const [recentAreas, setRecentAreas] = useState<RecentArea[]>([]);
  const [profileState, setProfileState] = useState<LiveProfileState>(defaultProfileState);

  const danmuEndRef = useRef<HTMLDivElement>(null);
  const sidebarDragRef = useRef<HTMLDivElement>(null);
  const headerDragRef = useRef<HTMLElement>(null);
  const loginPollBusyRef = useRef(false);
  const loginStatusCodeRef = useRef<number | null>(null);
  const qrcodeRefreshBusyRef = useRef(false);
  const qrLoginExpiresAtRef = useRef<number | null>(null);
  const qrLoginSessionNonceRef = useRef(0);
  const titleDirtyRef = useRef(false);
  const areaDirtyRef = useRef(false);
  const tagsDirtyRef = useRef(false);
  const activeUidRef = useRef<string | null>(null);
  const currentUserRef = useRef<User | null>(null);
  const syncStatusCacheHintRef = useRef("");
  const pendingLiveFlowHintSkipRef = useRef<"start" | "stop" | null>(null);
  const tagAuditBootstrapKeyRef = useRef("");
  const tagReviewBootstrapKeyRef = useRef("");

  useWindowDrag(sidebarDragRef, headerDragRef);

  const append = useCallback<AppLogFn>(
    (line: string, level: AppLogLevel = "info", options?: AppLogOptions) => {
      const message = line.trim();
      if (!message) {
        return;
      }
      const formatted = formatAppLogPayload(message, level);
      void studioApi.pushAppLog(formatted).catch(() => {
        setLogs((prev) => [formatted, ...prev].slice(0, 300));
      });
      const tone = resolveNoticeToneForLogLevel(level);
      if (tone && options?.notify !== false) {
        pushTopNotice({ text: message, tone });
      }
    },
    [pushTopNotice],
  );

  const syncTrayMenu = useCallback(async () => {
    await studioApi.refreshTrayMenu().catch(() => undefined);
  }, []);

  const appConfigController = useAppConfigController({
    append,
    syncTrayMenu,
  });
  const {
    state: {
      appConfig,
      localeSetting,
      linkageStatus,
      danmuOverlayVisible,
      savingConfig,
      savingLocale,
      hasPendingConfigChanges,
    },
    actions: {
      setDanmuOverlayVisible,
      setLinkageStatus,
      loadAppConfig,
      loadLinkageStatus,
      updateAppConfig,
      generateHttpUserAgent,
      refreshLiveClientVersion,
      resetAppBuvid,
      updateLocaleConfig,
      showDanmuOverlay,
      hideDanmuOverlay,
      saveAppConfig,
    },
  } = appConfigController;

  const applyProfileState = useCallback((nextState?: LiveProfileState | null) => {
    const normalized = normalizeProfileState(nextState);
    setProfileState(normalized);
  }, []);

  const coverController = useLiveCoverController({
    localeSetting,
    append,
    activeUidRef,
    currentUserRef,
    profileState,
    setCurrentUser,
    setProfileState,
    applyProfileState,
  });
  const {
    state: {
      cover,
      coverRenderSrc,
      pendingCoverUpload,
      coverHistory,
      coverAdvice,
      coverHistoryLoading,
      coverAdviceLoading,
    },
    refs: { coverDirtyRef, coverDraftVersionRef },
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
  } = coverController;

  const roomMetaController = useLiveRoomMetaController({
    localeSetting,
    append,
    activeUidRef,
    areaDirtyRef,
    setCurrentUser,
    cover,
    pendingCoverUpload,
    title,
    tags,
    tagAuditStatusMap,
    profileState,
  });
  const {
    state: {
      roomNews,
      partitions,
      parent,
      child,
      children,
      dirtyStatus,
      hasUnsavedChanges,
      unsavedItems,
      sectionStatus,
      hasAttentionStatus,
      hasPendingReviewOption,
      needsTagAuditBootstrap,
      needsTagReviewBootstrap,
    },
    refs: { roomNewsDirtyRef },
    actions: {
      setRoomNews,
      setParent,
      setChild,
      loadPartitions,
      submitRoomNews,
      changeParent,
      changeChild,
      changeRoomNews,
      resetRoomNews,
    },
  } = roomMetaController;

  const emoticonsController = useLiveEmoticons({
    activeUidRef,
    localeSetting,
    append,
  });
  const {
    state: { liveEmoticonPackages, liveEmoticonsLoading, liveEmoticonMap },
    actions: { loadLiveEmoticons, clearLiveEmoticons },
  } = emoticonsController;

  const hasLiveAuth = Boolean(currentUser?.uid?.trim() && !currentUser?.login_invalid);

  useEffect(() => {
    currentUserRef.current = currentUser;
  }, [currentUser]);

  const applyUserDraftValues = useCallback(
    (
      user: User,
      options?: {
        allowCover?: boolean;
        forceCover?: boolean;
        forceTitle?: boolean;
        forceArea?: boolean;
        forceTags?: boolean;
        forceRoomNews?: boolean;
      },
    ) => {
      const allowCover = options?.allowCover ?? true;
      const forceCover = options?.forceCover ?? false;
      const forceTitle = options?.forceTitle ?? false;
      const forceArea = options?.forceArea ?? false;
      const forceTags = options?.forceTags ?? false;
      const forceRoomNews = options?.forceRoomNews ?? false;

      if (allowCover) {
        applyCoverFromUser(user, forceCover);
      }
      if (forceTitle || !titleDirtyRef.current) {
        setTitle(user.last_title || "");
      }
      if (forceRoomNews || !roomNewsDirtyRef.current) {
        setRoomNews(user.last_room_news || "");
      }
      if (
        (forceArea || !areaDirtyRef.current) &&
        user.last_area_name.length >= 2
      ) {
        setParent(user.last_area_name[0] || "");
        setChild(user.last_area_name[1] || "");
      }
      if (forceTags || !tagsDirtyRef.current) {
        setTags([...(user.last_tags || [])]);
        setTagAuditStatusMap({});
        setTagInput("");
      }
    },
    [applyCoverFromUser, roomNewsDirtyRef, setChild, setParent, setRoomNews],
  );

  const refreshSession = useCallback(async () => {
    const res = await studioApi.syncLiveStatus();
    const nextSession = res.data || null;
    setSession(nextSession);
    const liveSessionState = resolveSessionLiveState(nextSession);
    if (!liveSessionState.isLive) {
      setRtmp(null);
      clearLiveStreamInfoCache();
    } else if (nextSession?.stream_info) {
      setRtmp(nextSession.stream_info);
    } else {
      const cacheUid = nextSession?.uid ?? activeUidRef.current;
      const cachedStreamInfo = readLiveStreamInfoCache(cacheUid);
      if (cachedStreamInfo) {
        setRtmp((prev) => prev || cachedStreamInfo);
      }
    }
    if (nextSession?.from_cache) {
      const errorCode = nextSession.error_code || "SYNC_FAILED";
      if (syncStatusCacheHintRef.current !== errorCode) {
        append(
          tf(localeSetting, "ui.ctrl.sync_status_cache_hint", { code: errorCode }),
          "warn",
          { notify: false },
        );
        syncStatusCacheHintRef.current = errorCode;
      }
    } else {
      syncStatusCacheHintRef.current = "";
    }
    await syncTrayMenu();
  }, [append, localeSetting, syncTrayMenu]);

  const handleRealtimeDanmuMessage = useCallback(
    (message: DanmuMsg) => {
      append(
        tf(localeSetting, "ui.ctrl.danmu_event", { cmd: message.type.toUpperCase() }),
        "info",
      );
    },
    [append, localeSetting],
  );

  const { danmus, setDanmus } = useDanmuMessageFeed({
    localeSetting,
    liveEmoticonMap,
    currentUserUid: hasLiveAuth ? currentUser?.uid : undefined,
    onRealtimeMessage: handleRealtimeDanmuMessage,
  });

  const accountController = useAccountController({
    localeSetting,
    append,
    qrcode,
    qrcodeKey,
    activeUidRef,
    currentUserRef,
    titleDirtyRef,
    areaDirtyRef,
    tagsDirtyRef,
    coverDirtyRef,
    roomNewsDirtyRef,
    coverDraftVersionRef,
    loginPollBusyRef,
    loginStatusCodeRef,
    qrcodeRefreshBusyRef,
    qrLoginExpiresAtRef,
    qrLoginSessionNonceRef,
    setQrLoginExpiresAt,
    setQrLoginRemainingSeconds,
    setQrcode,
    setQrcodeKey,
    setQrLoginTimedOut,
    setCurrentUser,
    setDanmuListening,
    setDanmus,
    setTitle,
    setParent,
    setChild,
    setTags,
    setCover,
    setTagInput,
    setRecentAreas,
    setAccounts,
    setShowFaceModal,
    applyProfileState,
    applyUserDraftValues,
    clearDanmuAssetsAndVoteState: clearLiveEmoticons,
    refreshSession,
    syncTrayMenu,
    requestConfirm,
  });
  const {
    actions: {
      cancelQrcodeLogin,
      loadSavedUser,
      loadAccounts,
      refreshCurrentUser,
      syncLiveRoomProfile,
      loadQrcode,
      pollLogin,
      switchAccount,
      logout,
      requestLogout,
    },
  } = accountController;

  const liveProfileActions = useLiveProfileActions({
    localeSetting,
    append,
    activeUidRef,
    requestConfirm,
    partitions,
    parent,
    child,
    title,
    tagInput,
    setParent,
    setChild,
    setTags,
    setTagAuditStatusMap,
    setTagInput,
    setProfileState,
    setCurrentUser,
    applyProfileState,
    areaDirtyRef,
  });
  const {
    actions: {
      submitArea,
      submitTitle,
      submitTags,
      refreshLiveTags,
      addTag,
      removeTag,
      applyRecentArea,
    },
  } = liveProfileActions;

  const liveBroadcastActions = useLiveBroadcastActions({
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
  });
  const {
    state: { liveFlowPending },
    actions: {
      startLive,
      stopLive,
      startDanmu,
      stopDanmu,
      submitDanmu,
    },
  } = liveBroadcastActions;

  const retryStartLive = useCallback(async () => {
    setShowFaceModal(false);
    await startLive("face_retry");
  }, [startLive]);

  const syncLiveRoomProfileRef = useRef(syncLiveRoomProfile);
  const refreshLiveCoverHistoryRef = useRef(refreshLiveCoverHistory);
  const refreshLiveCoverAdviceRef = useRef(refreshLiveCoverAdvice);
  syncLiveRoomProfileRef.current = syncLiveRoomProfile;
  refreshLiveCoverHistoryRef.current = refreshLiveCoverHistory;
  refreshLiveCoverAdviceRef.current = refreshLiveCoverAdvice;

  const syncLiveRoomProfileResources = useCallback(async (forceAllDrafts = false) => {
    const synced = await syncLiveRoomProfileRef.current(forceAllDrafts);
    await refreshLiveCoverHistoryRef.current();
    await refreshLiveCoverAdviceRef.current(
      synced && typeof synced === "object" && "cover" in synced ? synced.cover : undefined,
    );
    return synced;
  }, []);

  useEffect(() => {
    if (!hasLiveAuth || !hasPendingReviewOption) {
      return;
    }
    let alive = true;
    let syncing = false;
    const syncProfileAndTags = async () => {
      if (!alive || syncing) {
        return;
      }
      syncing = true;
      try {
        await syncLiveRoomProfileResources(false);
        await refreshLiveTags();
      } finally {
        syncing = false;
      }
    };

    void syncProfileAndTags();

    return () => {
      alive = false;
      syncing = false;
    };
  }, [hasLiveAuth, hasPendingReviewOption, refreshLiveTags, syncLiveRoomProfileResources]);

  useEffect(() => {
    if (hasLiveAuth) {
      return;
    }
    resetRoomNews();
    resetCoverState();
  }, [hasLiveAuth, resetCoverState, resetRoomNews]);

  useEffect(() => {
    if (!hasLiveAuth) {
      setTagAuditStatusMap({});
      tagAuditBootstrapKeyRef.current = "";
      tagReviewBootstrapKeyRef.current = "";
      return;
    }
    if (!hasPendingReviewOption) {
      return;
    }
    void refreshLiveTags();
  }, [hasLiveAuth, hasPendingReviewOption, currentUser?.uid, refreshLiveTags]);

  useEffect(() => {
    if (!hasLiveAuth || !currentUser?.uid) {
      return;
    }
    if (!needsTagAuditBootstrap && !needsTagReviewBootstrap) {
      return;
    }
    const baseKey = `${currentUser.uid}:${tagsToKey(tags)}`;
    const shouldBootstrapAudit = needsTagAuditBootstrap && tagAuditBootstrapKeyRef.current !== baseKey;
    const shouldBootstrapReview = needsTagReviewBootstrap && tagReviewBootstrapKeyRef.current !== baseKey;
    if (!shouldBootstrapAudit && !shouldBootstrapReview) {
      return;
    }
    if (shouldBootstrapAudit) {
      tagAuditBootstrapKeyRef.current = baseKey;
    }
    if (shouldBootstrapReview) {
      tagReviewBootstrapKeyRef.current = baseKey;
    }
    void refreshLiveTags();
  }, [
    currentUser?.uid,
    hasLiveAuth,
    needsTagAuditBootstrap,
    needsTagReviewBootstrap,
    refreshLiveTags,
    tags,
  ]);

  useStudioControllerEffects({
    cover,
    title,
    parent,
    child,
    tags,
    profileState,
    coverDirtyRef,
    titleDirtyRef,
    areaDirtyRef,
    tagsDirtyRef,
    danmuEndRef,
    danmus,
    refreshSession,
    loadSavedUser,
    loadAccounts,
    loadPartitions,
    loadAppConfig,
    loadLinkageStatus,
    currentUserUid: hasLiveAuth ? currentUser?.uid : undefined,
    hasLiveAuth,
    clearDanmuAssetsAndVoteState: clearLiveEmoticons,
    syncLiveRoomProfile: syncLiveRoomProfileResources,
    loadLiveEmoticons,
    qrcodeKey,
    qrLoginExpiresAt,
    setQrLoginRemainingSeconds,
    cancelQrcodeLogin,
    pollLogin,
    localeSetting,
    append,
    setSession,
    setRtmp,
    setDanmuListening,
    syncTrayMenu,
    pendingLiveFlowHintSkipRef,
    setDanmuOverlayVisible,
    setLogs,
    setLinkageStatus,
    retryStartLive,
  });

  return {
    state: {
      accounts,
      activeTab,
      appConfig,
      child,
      children,
      currentUser,
      danmuListening,
      danmuOverlayVisible,
      danmuText,
      danmus,
      liveEmoticonPackages,
      liveEmoticonsLoading,
      faceQr,
      faceQrContent,
      logs,
      linkageStatus,
      recentAreas,
      hasUnsavedChanges,
      hasAttentionStatus,
      profileState,
      sectionStatus,
      dirtyStatus,
      hasPendingConfigChanges,
      unsavedItems,
      parent,
      partitions,
      qrcode,
      qrLoginRemainingSeconds,
      qrLoginTimedOut,
      rtmp,
      liveFlowPending,
      session,
      showFaceModal,
      showLogs,
      savingConfig,
      savingLocale,
      tagInput,
      tags,
      tagAuditStatusMap,
      title,
      roomNews,
      cover,
      coverRenderSrc,
      coverAdvice,
      coverAdviceLoading,
      coverHistory,
      coverHistoryLoading,
      pendingCoverUpload,
    },
    actions: {
      changeParent,
      clearDanmus: () => setDanmus([]),
      clearLogs: async () => {
        await studioApi.clearAppLogs().catch(() => undefined);
        setLogs([]);
      },
      closeFaceModal: () => setShowFaceModal(false),
      closeLogs,
      loadAccounts,
      loadPartitions,
      loadQrcode,
      cancelQrcodeLogin,
      logout,
      requestLogout,
      pollLogin,
      refreshCurrentUser,
      retryStartLive,
      setActiveTab,
      setChild: changeChild,
      setDanmuText,
      updateAppConfig,
      generateHttpUserAgent,
      refreshLiveClientVersion,
      resetAppBuvid,
      updateLocaleConfig,
      saveAppConfig,
      showDanmuOverlay,
      hideDanmuOverlay,
      setTagInput,
      setTitle,
      setRoomNews: changeRoomNews,
      addTag,
      removeTag,
      selectCoverFile,
      selectHistoryCover,
      submitCover,
      refreshLiveTags,
      startDanmu,
      startLive,
      applyRecentArea,
      stopDanmu,
      stopLive,
      submitArea,
      submitDanmu,
      submitTags,
      submitTitle,
      submitRoomNews,
      switchAccount,
      syncLiveRoomProfile: async () => {
        await syncLiveRoomProfileResources(true);
        await refreshLiveTags();
      },
      toggleLogs,
    },
    refs: {
      danmuEndRef,
      headerDragRef,
      sidebarDragRef,
    },
  };
}
