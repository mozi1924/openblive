import { lazy, Suspense, useCallback, useState } from "react";
import "./App.css";
import { HeaderBar } from "./components/layout/HeaderBar";
import { LogDrawer } from "./components/layout/LogDrawer";
import { Sidebar } from "./components/layout/Sidebar";
import { FaceAuthModal } from "./components/shared/FaceAuthModal";
import { useStudio } from "./contexts/StudioContext";
import { AccountTab } from "./features/account/AccountTab";
import { DanmuTab } from "./features/danmu/DanmuTab";
import { LiveOnlineRankPanel } from "./features/danmu/LiveOnlineRankPanel";
import { LiveUserManagePanel } from "./features/danmu/LiveUserManagePanel";
import { ProjectTab } from "./features/project/ProjectTab";
import { SettingsTab } from "./features/settings/SettingsTab";
import { StreamTab } from "./features/stream/StreamTab";

const DashboardTab = lazy(() =>
  import("./features/dashboard/DashboardTab").then((module) => ({
    default: module.DashboardTab,
  })),
);

function App() {
  const { state } = useStudio();
  const [dashboardRefreshToken, setDashboardRefreshToken] = useState(0);
  const [dashboardRefreshing, setDashboardRefreshing] = useState(false);

  const handleRefreshDashboard = useCallback(() => {
    setDashboardRefreshToken((prev) => prev + 1);
  }, []);

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#080b10] text-[#eaeef6] select-none">
      <Sidebar />

      <main className="relative flex flex-1 flex-col overflow-hidden">
        <HeaderBar
          dashboardRefreshing={dashboardRefreshing}
          onRefreshDashboard={handleRefreshDashboard}
        />

        <div
          className={`flex-1 ${
            state.activeTab === "danmu"
              ? "overflow-hidden flex flex-col"
              : "overflow-y-auto p-8 app-scrollbar"
          }`}
        >
          {state.activeTab === "account" && <AccountTab />}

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

          {state.activeTab === "stream" && <StreamTab />}
          {state.activeTab === "danmu" && <DanmuTab />}
          {state.activeTab === "project" && <ProjectTab />}
          {state.activeTab === "settings" && <SettingsTab />}
        </div>

        <LogDrawer />
        <LiveOnlineRankPanel />
        <LiveUserManagePanel />
      </main>

      <FaceAuthModal />
    </div>
  );
}

export default App;
