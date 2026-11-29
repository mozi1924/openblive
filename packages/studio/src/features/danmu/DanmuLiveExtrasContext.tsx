import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useAppShell } from "../../contexts/AppShellContext";
import { useConfirmDialog } from "../../contexts/ConfirmDialogContext";
import { useLocale } from "../../contexts/I18nContext";
import { useDanmuVoteController } from "../../hooks/studio/useDanmuVoteController";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import { studioApi } from "../../services/studioApi";

type ControllerResult = ReturnType<typeof useDanmuVoteController>;

type DanmuLiveExtrasContextValue = {
  showLiveOnlineRankPanel: boolean;
  toggleLiveOnlineRankPanel: () => void;
  closeLiveOnlineRankPanel: () => void;
  state: ControllerResult["state"];
  actions: ControllerResult["actions"];
};

const DanmuLiveExtrasContext = createContext<DanmuLiveExtrasContextValue | null>(null);

export function DanmuLiveExtrasProvider({
  currentUserUid,
  hasLiveAuth,
  children,
}: {
  currentUserUid?: string;
  hasLiveAuth: boolean;
  children: ReactNode;
}) {
  const localeSetting = useLocale();
  const { activeTab, appendLog } = useAppShell();
  const { requestConfirm } = useConfirmDialog();
  const [showLiveOnlineRankPanel, setShowLiveOnlineRankPanel] = useState(false);

  const activeUidRef = useRef<string | null>(currentUserUid?.trim() || null);
  activeUidRef.current = currentUserUid?.trim() || null;

  const controller = useDanmuVoteController({
    activeUidRef,
    localeSetting,
    append: appendLog,
    requestConfirm,
  });

  const {
    loadLiveVoteData,
    loadLiveOnlineRank,
    clearLiveVoteState,
    clearLiveVoteSyncTimer,
    scheduleLiveVoteSync,
    setLiveOnlineRankData,
  } = controller.actions;

  useEffect(() => {
    if (activeTab !== "danmu") {
      setShowLiveOnlineRankPanel(false);
    }
  }, [activeTab]);

  useEffect(() => {
    if (!currentUserUid?.trim()) {
      clearLiveVoteState();
      return;
    }
    void loadLiveVoteData();
    void loadLiveOnlineRank({ silent: true });
  }, [clearLiveVoteState, currentUserUid, loadLiveOnlineRank, loadLiveVoteData]);

  useEffect(() => {
    if (activeTab !== "danmu" || !showLiveOnlineRankPanel || !hasLiveAuth) {
      return;
    }
    void loadLiveOnlineRank({ silent: true });
  }, [activeTab, hasLiveAuth, loadLiveOnlineRank, showLiveOnlineRankPanel]);

  useEffect(
    () => () => {
      clearLiveVoteSyncTimer();
    },
    [clearLiveVoteSyncTimer],
  );

  useTauriEvent(studioApi.listenStudioState, (event) => {
    if (event.kind !== "runtime.snapshot" || !hasLiveAuth) {
      return;
    }
    const onlineRank = event.data?.online_rank as
      | {
          online_num?: unknown;
          online_rank_items?: Array<Record<string, unknown>>;
        }
      | undefined;
    if (!onlineRank) {
      return;
    }
    const onlineRankItems = Array.isArray(onlineRank.online_rank_items)
      ? onlineRank.online_rank_items.map((item) => ({
          user_rank: Number(item.user_rank ?? 0),
          uid: String(item.uid ?? ""),
          name: String(item.name ?? ""),
          face: String(item.face ?? ""),
        }))
      : [];
    setLiveOnlineRankData({
      online_num: Number(onlineRank.online_num ?? 0),
      online_rank_items: onlineRankItems,
    });
  });

  useTauriEvent(studioApi.listenDanmuMessage, (message) => {
    if (message.cmd === "DM_INTERACTION" && message.interaction_event_type === 101) {
      scheduleLiveVoteSync();
    }
  });

  useTauriEvent(studioApi.listenDanmuMessageBatch, (batch) => {
    if (!Array.isArray(batch)) {
      return;
    }
    if (
      batch.some(
        (message) => message.cmd === "DM_INTERACTION" && message.interaction_event_type === 101,
      )
    ) {
      scheduleLiveVoteSync();
    }
  });

  const toggleLiveOnlineRankPanel = useCallback(() => {
    setShowLiveOnlineRankPanel((prev) => {
      const next = !prev;
      if (next) {
        void loadLiveOnlineRank();
      }
      return next;
    });
  }, [loadLiveOnlineRank]);

  const closeLiveOnlineRankPanel = useCallback(() => {
    setShowLiveOnlineRankPanel(false);
  }, []);

  const value = useMemo<DanmuLiveExtrasContextValue>(
    () => ({
      showLiveOnlineRankPanel,
      toggleLiveOnlineRankPanel,
      closeLiveOnlineRankPanel,
      state: controller.state,
      actions: controller.actions,
    }),
    [
      closeLiveOnlineRankPanel,
      controller.actions,
      controller.state,
      showLiveOnlineRankPanel,
      toggleLiveOnlineRankPanel,
    ],
  );

  return (
    <DanmuLiveExtrasContext.Provider value={value}>
      {children}
    </DanmuLiveExtrasContext.Provider>
  );
}

export function useDanmuLiveExtras(): DanmuLiveExtrasContextValue {
  const ctx = useContext(DanmuLiveExtrasContext);
  if (!ctx) {
    throw new Error("useDanmuLiveExtras must be used within DanmuLiveExtrasProvider");
  }
  return ctx;
}
