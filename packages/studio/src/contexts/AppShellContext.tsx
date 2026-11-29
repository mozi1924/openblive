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
import { useTopNotice } from "./TopNoticeContext";
import { studioApi } from "../services/studioApi";
import type { ActiveTab } from "../types/studio";
import {
  formatAppLogPayload,
  resolveNoticeToneForLogLevel,
  type AppLogFn,
  type AppLogLevel,
  type AppLogOptions,
} from "../utils/appLog";

type AppShellApi = {
  activeTab: ActiveTab;
  setActiveTab: Dispatch<SetStateAction<ActiveTab>>;
  showLogs: boolean;
  setShowLogs: Dispatch<SetStateAction<boolean>>;
  toggleLogs: () => void;
  closeLogs: () => void;
  appendLog: AppLogFn;
  revealMainWindowForAction: () => Promise<void>;
};

const defaultShellApi: AppShellApi = {
  activeTab: "account",
  setActiveTab: () => undefined,
  showLogs: false,
  setShowLogs: () => undefined,
  toggleLogs: () => undefined,
  closeLogs: () => undefined,
  appendLog: (line: string, level: AppLogLevel = "info") => {
    const formatted = formatAppLogPayload(line, level);
    if (formatted) {
      void studioApi.pushAppLog(formatted).catch(() => undefined);
    }
  },
  revealMainWindowForAction: async () => {
    await studioApi.revealMainWindow().catch(() => undefined);
  },
};

const AppShellContext = createContext<AppShellApi>(defaultShellApi);

export function AppShellProvider({ children }: { children: ReactNode }) {
  const { tf, resolveBackendMessage } = useI18n();
  const { pushTopNotice } = useTopNotice();
  const [activeTab, setActiveTab] = useState<ActiveTab>("account");
  const [showLogs, setShowLogs] = useState(false);

  const toggleLogs = useCallback(() => setShowLogs((prev) => !prev), []);
  const closeLogs = useCallback(() => setShowLogs(false), []);

  const appendLog = useCallback<AppLogFn>(
    (line: string, level: AppLogLevel = "info", options?: AppLogOptions) => {
      const message = line.trim();
      if (!message) {
        return;
      }
      const formatted = formatAppLogPayload(message, level);
      void studioApi.pushAppLog(formatted).catch(() => undefined);
      const tone = resolveNoticeToneForLogLevel(level);
      if (tone && options?.notify !== false) {
        pushTopNotice({ text: message, tone });
      }
    },
    [pushTopNotice],
  );

  const revealMainWindowForAction = useCallback(async () => {
    await studioApi.revealMainWindow().catch((error) => {
      appendLog(
        tf("ui.ctrl.reveal_failed", {
          msg: resolveBackendMessage(String(error)),
        }),
        "error",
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
