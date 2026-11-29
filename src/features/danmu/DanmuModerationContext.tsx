import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { useAppShell } from "../../contexts/AppShellContext";
import { useConfirmDialog } from "../../contexts/ConfirmDialogContext";
import { useLocale } from "../../contexts/I18nContext";
import { useTopNotice } from "../../contexts/TopNoticeContext";
import { useLiveUserManageController } from "../../hooks/studio/useLiveUserManageController";

type ControllerResult = ReturnType<typeof useLiveUserManageController>;

type DanmuModerationContextValue = {
  showUserManagePanel: boolean;
  toggleUserManagePanel: () => void;
  closeUserManagePanel: () => void;
  state: ControllerResult["state"];
  actions: ControllerResult["actions"];
};

const DanmuModerationContext = createContext<DanmuModerationContextValue | null>(null);

export function DanmuModerationProvider({
  currentUserUid,
  onPanelOpen,
  children,
}: {
  currentUserUid?: string;
  onPanelOpen?: () => void;
  children: ReactNode;
}) {
  const localeSetting = useLocale();
  const { activeTab, appendLog } = useAppShell();
  const { pushTopNotice } = useTopNotice();
  const { requestConfirm, getConfirmSelectValue } = useConfirmDialog();
  const [showUserManagePanel, setShowUserManagePanel] = useState(false);

  const controller = useLiveUserManageController({
    localeSetting,
    append: appendLog,
    currentUserUid,
    showUserManagePanel,
    requestConfirm,
    getConfirmSelectValue,
    notifyActionResult: pushTopNotice,
  });

  const { changeUserManageTab } = controller.actions;

  useEffect(() => {
    if (activeTab !== "danmu") {
      setShowUserManagePanel(false);
    }
  }, [activeTab]);

  const toggleUserManagePanel = useCallback(() => {
    setShowUserManagePanel((prev) => {
      const next = !prev;
      if (next) {
        changeUserManageTab("silent");
        onPanelOpen?.();
      }
      return next;
    });
  }, [changeUserManageTab, onPanelOpen]);

  const closeUserManagePanel = useCallback(() => {
    setShowUserManagePanel(false);
  }, []);

  const value = useMemo<DanmuModerationContextValue>(
    () => ({
      showUserManagePanel,
      toggleUserManagePanel,
      closeUserManagePanel,
      state: controller.state,
      actions: controller.actions,
    }),
    [
      closeUserManagePanel,
      controller.actions,
      controller.state,
      showUserManagePanel,
      toggleUserManagePanel,
    ],
  );

  return (
    <DanmuModerationContext.Provider value={value}>
      {children}
    </DanmuModerationContext.Provider>
  );
}

export function useDanmuModeration(): DanmuModerationContextValue {
  const ctx = useContext(DanmuModerationContext);
  if (!ctx) {
    throw new Error("useDanmuModeration must be used within DanmuModerationProvider");
  }
  return ctx;
}
