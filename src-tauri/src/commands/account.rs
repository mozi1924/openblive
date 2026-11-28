use crate::host::runtime_host;
use openblive_core::constants::CmdResult;
use openblive_core::models::{PollReq, UidReq};
use openblive_service::auth;
use openblive_service::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn get_login_qrcode(state: State<'_, AppState>) -> CmdResult {
    auth::get_login_qrcode(&state).await
}

#[tauri::command]
pub async fn poll_login_status(
    app: AppHandle,
    req: PollReq,
    state: State<'_, AppState>,
) -> CmdResult {
    auth::poll_login_status(&runtime_host(&app), req, &state).await
}

#[tauri::command]
pub async fn load_saved_config(state: State<'_, AppState>) -> CmdResult {
    auth::load_saved_config(&state).await
}

#[tauri::command]
pub async fn refresh_current_user(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    let host = crate::host::TauriRuntimeHost::new(app);
    auth::refresh_current_user(&host, &state).await
}

#[tauri::command]
pub async fn get_account_list(state: State<'_, AppState>) -> CmdResult {
    auth::get_account_list(&state).await
}

#[tauri::command]
pub async fn switch_account(app: AppHandle, req: UidReq, state: State<'_, AppState>) -> CmdResult {
    auth::switch_account(&runtime_host(&app), req, &state).await
}

#[tauri::command]
pub async fn logout(app: AppHandle, req: UidReq, state: State<'_, AppState>) -> CmdResult {
    let host = crate::host::TauriRuntimeHost::new(app);
    auth::logout(&host, req, &state).await
}
