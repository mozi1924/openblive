import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { AppShellProvider } from "./contexts/AppShellContext";
import { ConfirmDialogProvider } from "./contexts/ConfirmDialogContext";
import { I18nProvider } from "./contexts/I18nContext";
import { StudioProvider } from "./contexts/StudioContext";
import { TopNoticeProvider } from "./contexts/TopNoticeContext";
import { AppUpdateProvider } from "./features/project/AppUpdateContext";
import { DanmuOverlayApp } from "./overlay/DanmuOverlayApp";
import { installContextMenuGuard } from "./utils/contextMenu";

const windowLabel = getCurrentWindow().label;

document.documentElement.dataset.windowLabel = windowLabel;
document.body.dataset.windowLabel = windowLabel;
installContextMenuGuard();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {windowLabel === "overlay" ? (
      <DanmuOverlayApp />
    ) : (
      <I18nProvider>
        <TopNoticeProvider>
          <ConfirmDialogProvider>
            <AppShellProvider>
              <AppUpdateProvider>
                <StudioProvider>
                  <App />
                </StudioProvider>
              </AppUpdateProvider>
            </AppShellProvider>
          </ConfirmDialogProvider>
        </TopNoticeProvider>
      </I18nProvider>
    )}
  </React.StrictMode>,
);
