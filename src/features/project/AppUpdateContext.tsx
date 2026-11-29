import { createContext, useContext, useMemo, type ReactNode } from "react";
import { useAppShell } from "../../contexts/AppShellContext";
import { useConfirmDialog } from "../../contexts/ConfirmDialogContext";
import { useLocale } from "../../contexts/I18nContext";
import { useTopNotice } from "../../contexts/TopNoticeContext";
import { useAppUpdateController } from "../../hooks/studio/useAppUpdateController";

type AppUpdateContextValue = ReturnType<typeof useAppUpdateController>;

const defaultUpdateValue: AppUpdateContextValue = {
  state: {
    appVersion: "",
    appBundleType: null,
    availableAppUpdateVersion: null,
    checkingAppUpdate: false,
    installingAppUpdate: false,
  },
  actions: {
    checkAppUpdate: async () => undefined,
    downloadAndInstallAppUpdate: async () => undefined,
    runPlatformUpdateAction: async () => undefined,
  },
};

const AppUpdateContext = createContext<AppUpdateContextValue>(defaultUpdateValue);

export function AppUpdateProvider({ children }: { children: ReactNode }) {
  const localeSetting = useLocale();
  const { appendLog, revealMainWindowForAction, setActiveTab } = useAppShell();
  const { pushTopNotice } = useTopNotice();
  const { requestConfirm, requestAlert } = useConfirmDialog();

  const controller = useAppUpdateController({
    localeSetting,
    append: appendLog,
    notifyActionResult: pushTopNotice,
    requestConfirm,
    requestAlert,
    revealMainWindowForAction,
    setActiveTab,
  });

  const value = useMemo(() => controller, [controller]);

  return (
    <AppUpdateContext.Provider value={value}>{children}</AppUpdateContext.Provider>
  );
}

export function useAppUpdate(): AppUpdateContextValue {
  return useContext(AppUpdateContext);
}
