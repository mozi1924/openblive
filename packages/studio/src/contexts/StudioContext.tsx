import { createContext, useContext, useEffect, type ReactNode } from "react";
import { useSetLocale } from "./I18nContext";
import { DanmuLiveExtrasProvider } from "../features/danmu/DanmuLiveExtrasContext";
import { DanmuModerationProvider } from "../features/danmu/DanmuModerationContext";
import { useStudioController } from "../hooks/useStudioController";
import type { LocaleSetting } from "../utils/i18n";

type StudioControllerValue = ReturnType<typeof useStudioController>;

const StudioContext = createContext<StudioControllerValue | null>(null);

/**
 * Provides the studio controller state, actions, and refs alongside
 * danmu live-extras and moderation contexts for the main window tree.
 */
export function StudioProvider({ children }: { children: ReactNode }) {
  const controller = useStudioController();
  const locale = (controller.state.appConfig?.locale || "auto") as LocaleSetting;
  const setLocale = useSetLocale();

  useEffect(() => {
    setLocale(locale);
  }, [locale, setLocale]);

  const hasLiveAuth = Boolean(
    controller.state.currentUser?.uid?.trim() && !controller.state.currentUser?.login_invalid,
  );

  return (
    <StudioContext.Provider value={controller}>
      <DanmuLiveExtrasProvider
        currentUserUid={hasLiveAuth ? controller.state.currentUser?.uid : undefined}
        hasLiveAuth={hasLiveAuth}
      >
        <DanmuModerationProvider currentUserUid={controller.state.currentUser?.uid}>
          {children}
        </DanmuModerationProvider>
      </DanmuLiveExtrasProvider>
    </StudioContext.Provider>
  );
}

/** Reads the shared studio controller context inside StudioProvider. */
export function useStudio(): StudioControllerValue {
  const value = useContext(StudioContext);
  if (!value) {
    throw new Error("useStudio must be used within StudioProvider");
  }
  return value;
}
