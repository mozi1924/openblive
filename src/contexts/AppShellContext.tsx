import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type Dispatch,
  type ReactNode,
  type SetStateAction,
} from "react";
import { useI18n } from "./I18nContext";
import { studioApi } from "../services/studioApi";
import type { ActiveTab } from "../types/studio";

type AppShellApi = {
  activeTab: ActiveTab;
  setActiveTab: Dispatch<SetStateAction<ActiveTab>>;
  showLogs: boolean;
  setShowLogs: Dispatch<SetStateAction<boolean>>;
  toggleLogs: () => void;
  closeLogs: () => void;
  appendLog: (line: string) => void;
  revealMainWindowForAction: () => Promise<void>;
};

const defaultShellApi: AppShellApi = {
  activeTab: "account",
  setActiveTab: () => undefined,
  showLogs: false,
  setShowLogs: () => undefined,
  toggleLogs: () => undefined,
  closeLogs: () => undefined,
  appendLog: (line: string) => {
    const message = line.trim();
    if (message) {
      void studioApi.pushAppLog(message).catch(() => undefined);
    }
  },
  revealMainWindowForAction: async () => {
    await studioApi.revealMainWindow().catch(() => undefined);
  },
};

const AppShellContext = createContext<AppShellApi>(defaultShellApi);

export function AppShellProvider({ children }: { children: ReactNode }) {
  const { tf, resolveBackendMessage } = useI18n();
  const [activeTab, setActiveTab] = useState<ActiveTab>("account");
  const [showLogs, setShowLogs] = useState(false);

  const toggleLogs = useCallback(() => setShowLogs((prev) => !prev), []);
  const closeLogs = useCallback(() => setShowLogs(false), []);

  const appendLog = useCallback((line: string) => {
    const message = line.trim();
    if (!message) {
      return;
    }
    void studioApi.pushAppLog(message).catch(() => undefined);
  }, []);

  const revealMainWindowForAction = useCallback(async () => {
    await studioApi.revealMainWindow().catch((error) => {
      appendLog(
        tf("ui.ctrl.reveal_failed", {
          msg: resolveBackendMessage(String(error)),
        }),
      );
    });
  }, [appendLog, resolveBackendMessage, tf]);

  const api = useMemo<AppShellApi>(
    () => ({
      activeTab,
      setActiveTab,
      showLogs,
      setShowLogs,
      toggleLogs,
      closeLogs,
      appendLog,
      revealMainWindowForAction,
    }),
    [activeTab, appendLog, closeLogs, revealMainWindowForAction, showLogs, toggleLogs],
  );

  return <AppShellContext.Provider value={api}>{children}</AppShellContext.Provider>;
}

export function useAppShell(): AppShellApi {
  return useContext(AppShellContext);
}
