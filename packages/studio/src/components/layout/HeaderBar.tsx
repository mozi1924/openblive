import { useCallback, useState } from "react";
import { PanelTop, RefreshCw, Shield, Trash2, Users } from "lucide-react";
import { useI18n } from "../../contexts/I18nContext";
import { useStudio } from "../../contexts/StudioContext";
import { useDanmuLiveExtras } from "../../features/danmu/DanmuLiveExtrasContext";
import { useDanmuModeration } from "../../features/danmu/DanmuModerationContext";

type HeaderBarProps = {
  onRefreshDashboard: () => void;
  dashboardRefreshing?: boolean;
};

export function HeaderBar({
  onRefreshDashboard,
  dashboardRefreshing = false,
}: HeaderBarProps) {
  const { t, tf } = useI18n();
  const {
    state: { activeTab, danmus, danmuOverlayVisible, currentUser },
    actions: {
      loadAccounts,
      refreshCurrentUser,
      syncLiveRoomProfile,
      loadPartitions,
      showDanmuOverlay: onShowDanmuOverlay,
      hideDanmuOverlay: onHideDanmuOverlay,
      clearDanmus: onClearDanmus,
    },
    refs: { headerDragRef },
  } = useStudio();
  const [streamSyncing, setStreamSyncing] = useState(false);
  const [accountsRefreshing, setAccountsRefreshing] = useState(false);

  const handleSyncStream = useCallback(async () => {
    if (streamSyncing) {
      return;
    }
    setStreamSyncing(true);
    try {
      await Promise.all([syncLiveRoomProfile(), loadPartitions()]);
    } finally {
      setStreamSyncing(false);
    }
  }, [loadPartitions, streamSyncing, syncLiveRoomProfile]);

  const handleRefreshAccounts = useCallback(async () => {
    if (accountsRefreshing) {
      return;
    }
    setAccountsRefreshing(true);
    try {
      await loadAccounts();
      if (currentUser) {
        await refreshCurrentUser();
      }
    } finally {
      setAccountsRefreshing(false);
    }
  }, [accountsRefreshing, currentUser, loadAccounts, refreshCurrentUser]);

  const danmuCount = danmus.length;
  const onSyncStream = handleSyncStream;
  const onRefreshAccounts = handleRefreshAccounts;
  const {
    showLiveOnlineRankPanel: liveOnlineRankPanelOpen,
    toggleLiveOnlineRankPanel: onToggleLiveOnlineRankPanel,
    closeLiveOnlineRankPanel,
  } = useDanmuLiveExtras();
  const {
    showUserManagePanel: userManagePanelOpen,
    toggleUserManagePanel: onToggleUserManagePanel,
    closeUserManagePanel,
  } = useDanmuModeration();
  const title = t(`ui.header.title.${activeTab}`);
  const description = t(`ui.header.desc.${activeTab}`);
  const showAccountRefresh = activeTab === "account";
  const showStreamSync = activeTab === "stream";
  const showDashboardRefresh = activeTab === "dashboard";
  const showDanmuHeader = activeTab === "danmu";
  const showDefaultActions = showAccountRefresh || showStreamSync || showDashboardRefresh;
  const headerActionButtonClass =
    "flex items-center rounded-lg border border-white/8 bg-white/5 px-3 py-1.5 text-xs font-semibold text-gray-200 transition-all duration-200 active:scale-95 hover:border-bili-blue/30 hover:bg-white/10 hover:text-white disabled:cursor-not-allowed disabled:opacity-60";

  return (
    <header
      ref={headerDragRef}
      data-tauri-drag-region="deep"
      className="drag-region flex h-12 shrink-0 items-center justify-between border-b border-[#131b2b] bg-[#0a0e17] px-6"
    >
      {showDanmuHeader ? (
        <>
          <div className="flex items-center" data-tauri-drag-region="deep">
            <div>
              <div className="flex items-center gap-2">
                <span className="text-sm font-bold tracking-wide text-white">
                  {t("ui.danmu.feed_title")}
                </span>
                <span className="rounded-full border border-bili-blue/20 bg-bili-blue/10 px-2 py-0.5 text-[10px] font-mono font-bold text-bili-blue">
                  {tf("ui.danmu.feed_count", { count: danmuCount })}
                </span>
              </div>
              <p className="text-[10px] font-medium text-gray-500">WebSocket Event Stream</p>
            </div>
          </div>

          <div data-tauri-drag-region="false" className="no-drag flex shrink-0 items-center gap-2">
            <button
              onClick={() => {
                closeUserManagePanel();
                onToggleLiveOnlineRankPanel();
              }}
              className={`flex items-center space-x-1.5 rounded-lg px-3 py-1.5 text-xs font-bold transition-all active:scale-95 ${
                liveOnlineRankPanelOpen
                  ? "border border-bili-blue/30 bg-bili-blue/15 text-bili-blue"
                  : "border border-white/8 bg-white/5 text-gray-200 hover:border-white/15 hover:bg-white/10"
              }`}
              title={t("ui.danmu.online_rank.toggle")}
            >
              <Users className="h-3.5 w-3.5" />
              <span>{t("ui.danmu.online_rank.panel_title")}</span>
            </button>

            <button
              onClick={() => {
                closeLiveOnlineRankPanel();
                onToggleUserManagePanel();
              }}
              className={`flex items-center space-x-1.5 rounded-lg px-3 py-1.5 text-xs font-bold transition-all active:scale-95 ${
                userManagePanelOpen
                  ? "border border-rose-300/30 bg-rose-500/16 text-rose-200"
                  : "border border-white/8 bg-white/5 text-gray-200 hover:border-white/15 hover:bg-white/10"
              }`}
              title={t("ui.danmu.user_manage.toggle")}
            >
              <Shield className="h-3.5 w-3.5" />
              <span>{t("ui.danmu.user_manage.panel_title")}</span>
            </button>

            <button
              onClick={() =>
                void (danmuOverlayVisible ? onHideDanmuOverlay() : onShowDanmuOverlay())
              }
              className={`flex items-center space-x-1.5 rounded-lg px-3 py-1.5 text-xs font-bold transition-all active:scale-95 ${
                danmuOverlayVisible
                  ? "border border-amber-500/25 bg-amber-500/12 text-amber-300 hover:bg-amber-500/20"
                  : "border border-white/8 bg-white/5 text-gray-200 hover:border-white/15 hover:bg-white/10"
              }`}
            >
              <PanelTop className="h-3.5 w-3.5" />
              <span>
                {danmuOverlayVisible
                  ? t("ui.overlay.hide")
                  : t("ui.overlay.show")}
              </span>
            </button>

            <button
              onClick={onClearDanmus}
              className="rounded-lg border border-white/5 bg-white/3 p-2 text-gray-400 transition-all hover:border-white/10 hover:bg-white/5 hover:text-white active:scale-95"
              title={t("ui.danmu.clear_wall")}
            >
              <Trash2 className="h-4 w-4" />
            </button>
          </div>
        </>
      ) : (
        <>
          <div data-tauri-drag-region="deep">
            <h2 className="text-sm font-bold leading-none text-white">{title}</h2>
            <p className="mt-0.5 text-[10px] text-gray-500">{description}</p>
          </div>

          {showDefaultActions ? (
            <div data-tauri-drag-region="false" className="no-drag flex shrink-0 space-x-2">
              {showStreamSync ? (
                <button
                  type="button"
                  disabled={streamSyncing}
                  onClick={() => void onSyncStream()}
                  className={headerActionButtonClass}
                >
                  <RefreshCw className={`mr-1.5 h-3.5 w-3.5 ${streamSyncing ? "animate-spin" : ""}`} />
                  {t("ui.header.btn.sync_stream")}
                </button>
              ) : null}

              {showDashboardRefresh ? (
                <button
                  type="button"
                  disabled={dashboardRefreshing}
                  onClick={onRefreshDashboard}
                  className={headerActionButtonClass}
                >
                  <RefreshCw className={`mr-1.5 h-3.5 w-3.5 ${dashboardRefreshing ? "animate-spin" : ""}`} />
                  {dashboardRefreshing
                    ? t("ui.dashboard.refreshing")
                    : t("ui.dashboard.refresh")}
                </button>
              ) : null}

              {showAccountRefresh ? (
                <button
                  type="button"
                  disabled={accountsRefreshing}
                  onClick={() => void onRefreshAccounts()}
                  className={headerActionButtonClass}
                >
                  <RefreshCw className={`mr-1.5 h-3.5 w-3.5 ${accountsRefreshing ? "animate-spin" : ""}`} />
                  {t("ui.header.btn.refresh_accounts")}
                </button>
              ) : null}
            </div>
          ) : (
            <div />
          )}
        </>
      )}
    </header>
  );
}
