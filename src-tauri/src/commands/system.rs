use crate::host::{runtime_host, TauriRuntimeHost};
use crate::window::{
    apply_overlay_window_config, hide_overlay_window, is_wayland_session, show_overlay_window,
    sync_overlay_window_from_config, DANMU_OVERLAY_LABEL,
};
use openblive_core::config::save_config;
use openblive_core::constants::CmdResult;
use openblive_core::models::{AppConfigReq, AppConfigsReq, AppLogReq, QrRenderReq};
use openblive_core::response::wrap_ok;
use openblive_service::state::AppState;
use openblive_service::system;
use serde_json::json;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>) -> CmdResult {
    system::get_session(&state).await
}

#[tauri::command]
pub async fn get_app_config(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    system::get_app_config(&state, crate::tray::has_tray(&app)).await
}

#[tauri::command]
pub async fn generate_http_user_agent() -> CmdResult {
    system::generate_http_user_agent()
}

#[tauri::command]
pub async fn set_app_config(
    app: AppHandle,
    req: AppConfigReq,
    state: State<'_, AppState>,
) -> CmdResult {
    system::set_app_config(&runtime_host(&app), &state, req).await?;
    sync_overlay_window_from_config(app.clone(), &state).await;
    crate::tray::sync_dock_visibility(&app);
    crate::tray::refresh_tray_menu(&app);
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn set_app_configs(
    app: AppHandle,
    req: AppConfigsReq,
    state: State<'_, AppState>,
) -> CmdResult {
    system::set_app_configs(&runtime_host(&app), &state, req).await?;
    sync_overlay_window_from_config(app.clone(), &state).await;
    crate::tray::sync_dock_visibility(&app);
    crate::tray::refresh_tray_menu(&app);
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn get_linkage_status(state: State<'_, AppState>) -> CmdResult {
    let result = system::get_linkage_status(&state).await;
    Ok(wrap_ok(result))
}

#[tauri::command]
pub async fn refresh_tray_menu(app: AppHandle) -> CmdResult {
    crate::tray::refresh_tray_menu(&app);
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn reveal_main_window(app: AppHandle) -> CmdResult {
    crate::tray::reveal_main_window(&app);
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn restart_app(app: AppHandle) -> CmdResult {
    crate::window::persist_all_managed_window_states(&app);
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        app_handle.restart();
    });
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn show_danmu_overlay(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    let config = {
        let runtime = state.runtime.lock().await;
        runtime.config.clone()
    };
    show_overlay_window(&app, &config)?;
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn hide_danmu_overlay(app: AppHandle) -> CmdResult {
    hide_overlay_window(&app);
    Ok(wrap_ok(json!({})))
}

#[tauri::command]
pub async fn set_danmu_overlay_pinned(
    app: AppHandle,
    pinned: bool,
    state: State<'_, AppState>,
) -> CmdResult {
    let is_wayland = is_wayland_session();
    let config = {
        let mut runtime = state.runtime.lock().await;
        runtime.config.danmu_overlay_always_on_top = pinned;
        save_config(&state.config_path, &runtime.config, &state.master_key);
        runtime.config.clone()
    };

    if let Some(window) = app.get_webview_window(DANMU_OVERLAY_LABEL) {
        apply_overlay_window_config(&window, &config)?;
    }

    Ok(wrap_ok(
        json!({ "always_on_top": pinned, "is_wayland": is_wayland }),
    ))
}

#[tauri::command]
pub async fn get_version() -> CmdResult {
    Ok(wrap_ok(json!({ "version": env!("CARGO_PKG_VERSION") })))
}

#[tauri::command]
pub async fn render_qrcode(req: QrRenderReq) -> CmdResult {
    system::render_qrcode(req)
}

#[tauri::command]
pub async fn push_app_log(
    app: AppHandle,
    req: AppLogReq,
    state: State<'_, AppState>,
) -> CmdResult {
    let host = TauriRuntimeHost::new(app);
    let (line, logs) = system::emit_app_log_line(&host, &state, &req.message).await;
    Ok(wrap_ok(json!({ "line": line, "logs": logs })))
}

#[tauri::command]
pub async fn get_app_logs(state: State<'_, AppState>) -> CmdResult {
    system::get_app_logs(&state).await
}

#[tauri::command]
pub async fn clear_app_logs(state: State<'_, AppState>) -> CmdResult {
    system::clear_app_logs(&state).await
}
