import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import "./App.css";
import { HeaderBar } from "./components/layout/HeaderBar";
import { LogDrawer } from "./components/layout/LogDrawer";
import { Sidebar } from "./components/layout/Sidebar";
import { FaceAuthModal } from "./components/shared/FaceAuthModal";
import { useSetLocale } from "./contexts/I18nContext";
import { AccountTab } from "./features/account/AccountTab";
import { DanmuModerationProvider } from "./features/danmu/DanmuModerationContext";
import { DanmuTab } from "./features/danmu/DanmuTab";
import { LiveOnlineRankPanel } from "./features/danmu/LiveOnlineRankPanel";
import { LiveUserManagePanel } from "./features/danmu/LiveUserManagePanel";
import { SettingsTab } from "./features/settings/SettingsTab";
import { ProjectTab } from "./features/project/ProjectTab";
import { StreamTab } from "./features/stream/StreamTab";
import { useStudioController } from "./hooks/useStudioController";
import type { LocaleSetting } from "./utils/i18n";
import { resolveSessionLiveState } from "./utils/liveStatus";

const DashboardTab = lazy(() =>
  import("./features/dashboard/DashboardTab").then((module) => ({
    default: module.DashboardTab,
  })),
);

function App() {
  const controller = useStudioController();
  const { actions, refs, state } = controller;
  const locale = (state.appConfig?.locale || "auto") as LocaleSetting;
  const setLocale = useSetLocale();
  const liveSessionState = resolveSessionLiveState(state.session);
  const [dashboardRefreshToken, setDashboardRefreshToken] = useState(0);
  const [dashboardRefreshing, setDashboardRefreshing] = useState(false);
  const [streamSyncing, setStreamSyncing] = useState(false);
  const [accountsRefreshing, setAccountsRefreshing] = useState(false);

  useEffect(() => {
    setLocale(locale);
  }, [locale, setLocale]);

  const handleSyncStream = useCallback(async () => {
    if (streamSyncing) {
      return;
    }
    setStreamSyncing(true);
    try {
      await Promise.all([actions.syncLiveRoomProfile(), actions.loadPartitions()]);
    } finally {
      setStreamSyncing(false);
    }
  }, [actions, streamSyncing]);

  const handleRefreshAccounts = useCallback(async () => {
    if (accountsRefreshing) {
      return;
    }
    setAccountsRefreshing(true);
    try {
      await actions.loadAccounts();
      if (state.currentUser) {
        await actions.refreshCurrentUser();
      }
    } finally {
      setAccountsRefreshing(false);
    }
  }, [accountsRefreshing, actions, state.currentUser]);

  const handleRefreshDashboard = useCallback(() => {
    setDashboardRefreshToken((prev) => prev + 1);
  }, []);

  return (
    <DanmuModerationProvider
      currentUserUid={state.currentUser?.uid}
      onPanelOpen={actions.closeLiveOnlineRankPanel}
    >
      <div className="flex h-screen w-screen overflow-hidden bg-[#080b10] text-[#eaeef6] select-none">
        <Sidebar
          activeTab={state.activeTab}
          roomId={state.session?.room_id}
          roomBaseHost={state.appConfig?.host_live_web}
          liveSessionPhase={liveSessionState.phase}
          showLogs={state.showLogs}
          sidebarDragRef={refs.sidebarDragRef}
          currentUser={state.currentUser}
          onSelectTab={actions.setActiveTab}
          onToggleLogs={actions.toggleLogs}
        />

        <main className="relative flex flex-1 flex-col overflow-hidden">
          <HeaderBar
            activeTab={state.activeTab}
            headerDragRef={refs.headerDragRef}
            onRefreshAccounts={handleRefreshAccounts}
            onSyncStream={handleSyncStream}
            onRefreshDashboard={handleRefreshDashboard}
            accountsRefreshing={accountsRefreshing}
            streamSyncing={streamSyncing}
            dashboardRefreshing={dashboardRefreshing}
            danmuCount={state.danmus.length}
            danmuOverlayVisible={state.danmuOverlayVisible}
            liveOnlineRankPanelOpen={state.showLiveOnlineRankPanel}
            onShowDanmuOverlay={actions.showDanmuOverlay}
            onHideDanmuOverlay={actions.hideDanmuOverlay}
            onToggleLiveOnlineRankPanel={() => {
              actions.toggleLiveOnlineRankPanel();
              if (!state.showLiveOnlineRankPanel) {
                void actions.refreshLiveOnlineRank();
              }
            }}
            onClearDanmus={actions.clearDanmus}
          />

        <div className={`flex-1 ${state.activeTab === "danmu" ? "overflow-hidden flex flex-col" : "overflow-y-auto p-8 app-scrollbar"}`}>
          {state.activeTab === "account" && (
            <AccountTab
              accounts={state.accounts}
              currentUser={state.currentUser}
              qrcode={state.qrcode}
              qrLoginRemainingSeconds={state.qrLoginRemainingSeconds}
              qrLoginTimedOut={state.qrLoginTimedOut}
              onLoadQrcode={actions.loadQrcode}
              onCancelQrcodeLogin={actions.cancelQrcodeLogin}
              onRequestLogout={actions.requestLogout}
              onPollLogin={actions.pollLogin}
              onSwitchAccount={actions.switchAccount}
            />
          )}

          {state.activeTab === "dashboard" && (
            <Suspense
              fallback={
                <div className="flat-panel rounded-3xl px-8 py-14 text-center text-sm text-gray-400">
                  Loading dashboard...
                </div>
              }
            >
              <DashboardTab
                currentUid={state.currentUser?.uid ?? null}
                refreshToken={dashboardRefreshToken}
                onRefreshingChange={setDashboardRefreshing}
              />
            </Suspense>
          )}

          {state.activeTab === "stream" && (
            <StreamTab
              state={state}
              actions={{
                onSelectTab: actions.setActiveTab,
                onChangeChild: actions.setChild,
                onChangeParent: actions.changeParent,
                onChangeTagInput: actions.setTagInput,
                onChangeTitle: actions.setTitle,
                onChangeRoomNews: actions.setRoomNews,
                onAddTag: actions.addTag,
                onSelectCoverFile: actions.selectCoverFile,
                onSelectHistoryCover: actions.selectHistoryCover,
                onRemoveTag: actions.removeTag,
                onStartLive: actions.startLive,
                onStopLive: actions.stopLive,
                onApplyRecentArea: actions.applyRecentArea,
                onSubmitArea: actions.submitArea,
                onSubmitCover: actions.submitCover,
                onSubmitTitle: actions.submitTitle,
                onSubmitRoomNews: actions.submitRoomNews,
              }}
            />
          )}

          {state.activeTab === "danmu" && (
            <DanmuTab
              appConfig={state.appConfig}
              currentUser={state.currentUser}
              danmuEndRef={refs.danmuEndRef}
              danmuText={state.danmuText}
              danmus={state.danmus}
              liveEmoticonPackages={state.liveEmoticonPackages}
              liveEmoticonsLoading={state.liveEmoticonsLoading}
              liveVotePanel={state.liveVotePanel}
              liveVoteHistory={state.liveVoteHistory}
              liveVoteLoading={state.liveVoteLoading}
              liveVoteSubmitting={state.liveVoteSubmitting}
              liveVoteTerminating={state.liveVoteTerminating}
              liveVoteQuestion={state.liveVoteQuestion}
              liveVoteOptionA={state.liveVoteOptionA}
              liveVoteOptionB={state.liveVoteOptionB}
              liveVoteDuration={state.liveVoteDuration}
              liveVoteSelectedTemplateId={state.liveVoteSelectedTemplateId}
              onChangeDanmuText={actions.setDanmuText}
              onRefreshLiveVoteData={actions.refreshLiveVoteData}
              onApplyLiveVoteTemplate={actions.applyLiveVoteTemplate}
              onClearLiveVoteDraft={actions.clearLiveVoteDraft}
              onChangeLiveVoteQuestion={actions.setLiveVoteQuestion}
              onChangeLiveVoteOptionA={actions.setLiveVoteOptionA}
              onChangeLiveVoteOptionB={actions.setLiveVoteOptionB}
              onChangeLiveVoteDuration={actions.setLiveVoteDuration}
              onCreateLiveVote={actions.createLiveVote}
              onTerminateLiveVote={actions.terminateLiveVote}
              onSendDanmu={actions.submitDanmu}
            />
          )}

          {state.activeTab === "project" && <ProjectTab />}

          {state.activeTab === "settings" && (
            <SettingsTab
              appConfig={state.appConfig}
              hasPendingConfigChanges={state.hasPendingConfigChanges}
              savingConfig={state.savingConfig}
              savingLocale={state.savingLocale}
              onChangeConfig={actions.updateAppConfig}
              onChangeLocale={actions.updateLocaleConfig}
              onSaveConfig={actions.saveAppConfig}
              onGenerateHttpUserAgent={actions.generateHttpUserAgent}
            />
          )}
        </div>

        {state.showLogs && (
          <LogDrawer
            logs={state.logs}
            onClearLogs={actions.clearLogs}
            onClose={actions.closeLogs}
          />
        )}

        {state.activeTab === "danmu" && state.showLiveOnlineRankPanel && (
          <LiveOnlineRankPanel
            liveOnlineRankLoading={state.liveOnlineRankLoading}
            liveOnlineRankItems={state.liveOnlineRankData?.online_rank_items || []}
            onlineAudienceCount={state.liveOnlineRankData?.online_num || 0}
            onRefresh={actions.refreshLiveOnlineRank}
            onClose={actions.closeLiveOnlineRankPanel}
          />
        )}

        <LiveUserManagePanel />
      </main>

      {state.showFaceModal && (
        <FaceAuthModal
          faceQr={state.faceQr}
          faceQrContent={state.faceQrContent}
          onClose={actions.closeFaceModal}
          onRetry={actions.retryStartLive}
        />
      )}
    </div>
    </DanmuModerationProvider>
  );
}

export default App;
