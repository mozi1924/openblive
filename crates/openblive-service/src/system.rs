use crate::live::common::normalize_live_control_mode;
use crate::live::obs_ws_probe;
use crate::state::{AppState, RuntimeState};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use openblive_core::config::save_config;
use openblive_core::constants::{CmdResult, DEFAULT_TTS_VOICE};
use openblive_core::endpoints;
use openblive_core::host::RuntimeHost;
use openblive_core::i18n::normalize_locale_setting;
use openblive_core::models::{AppConfigReq, AppConfigsReq, QrRenderReq};
use openblive_core::response::wrap_ok;
use qrcode_generator::qr::{Encoder, ErrorCorrection};
use qrcode_generator::Renderer;
use serde_json::json;
use std::sync::Arc;
use tokio::time::Duration;

const OBS_KEEPALIVE_INTERVAL_SECS: u64 = 15;
const APP_LOG_LIMIT: usize = 300;

fn now_hms() -> String {
    jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string()
}

pub fn normalize_danmu_overlay_opacity(value: u8) -> u8 {
    value.clamp(40, 100)
}

fn push_app_log_buffer(runtime: &mut RuntimeState, line: String) {
    runtime.app_logs.insert(0, line);
    if runtime.app_logs.len() > APP_LOG_LIMIT {
        runtime.app_logs.truncate(APP_LOG_LIMIT);
    }
}

pub fn render_qr_data_url(
    content: &str,
    width: Option<u32>,
    _margin: Option<u32>,
) -> Result<String, String> {
    let normalized = content.trim();
    if normalized.is_empty() {
        return Ok(String::new());
    }
    if normalized.starts_with("data:image/") {
        return Ok(normalized.to_string());
    }

    let size = width.unwrap_or(220).clamp(120, 1024) as usize;
    let symbol = Encoder::new(ErrorCorrection::Medium)
        .encode_text(normalized)
        .map_err(|error| format!("i18n.system.error.qrcode_render_failed: {error}"))?;
    let png = Renderer::new(&symbol, size)
        .to_png_vec()
        .map_err(|error| format!("i18n.system.error.qrcode_render_failed: {error}"))?;
    Ok(format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(png)
    ))
}

pub async fn emit_app_log_line(
    host: &dyn RuntimeHost,
    state: &AppState,
    message: &str,
) -> (String, Vec<String>) {
    let message = message.trim();
    if message.is_empty() {
        return (String::new(), Vec::new());
    }
    let line = format!("[{}] {}", now_hms(), message);
    let logs = {
        let mut runtime = state.runtime.lock().await;
        push_app_log_buffer(&mut runtime, line.clone());
        runtime.app_logs.clone()
    };
    host.emit_event(
        "app-log",
        json!({ "line": line.clone(), "logs": logs.clone() }),
    );
    (line, logs)
}

fn apply_app_config_value(
    runtime: &mut RuntimeState,
    key: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    match key {
        "min_to_tray" => {
            runtime.config.min_to_tray = value.as_bool().unwrap_or(true);
        }
        "hide_dock_on_minimize" => {
            runtime.config.hide_dock_on_minimize = value.as_bool().unwrap_or(false);
        }
        "danmu_overlay_enabled" => {
            runtime.config.danmu_overlay_enabled = value.as_bool().unwrap_or(true);
        }
        "danmu_overlay_opacity" => {
            let next_opacity = value
                .as_u64()
                .and_then(|raw| u8::try_from(raw).ok())
                .unwrap_or(55);
            runtime.config.danmu_overlay_opacity = normalize_danmu_overlay_opacity(next_opacity);
        }
        "danmu_overlay_always_on_top" => {
            runtime.config.danmu_overlay_always_on_top = value.as_bool().unwrap_or(false);
        }
        "live_control_mode" => {
            let mode = value.as_str().unwrap_or("none").trim();
            runtime.config.live_control_mode = match mode {
                "obs_ws" => "obs_ws".to_string(),
                "command" => "command".to_string(),
                _ => "none".to_string(),
            };
        }
        "obs_ws_enabled" => {
            runtime.config.obs_ws_enabled = value.as_bool().unwrap_or(false);
        }
        "obs_ws_url" => {
            runtime.config.obs_ws_url = value.as_str().unwrap_or("").to_string();
        }
        "obs_ws_password" => {
            runtime.config.obs_ws_password = value.as_str().unwrap_or("").to_string();
        }
        "obs_ws_auto_start_on_live" => {
            runtime.config.obs_ws_auto_start_on_live = value.as_bool().unwrap_or(false);
        }
        "obs_ws_auto_stop_on_live_end" => {
            runtime.config.obs_ws_auto_stop_on_live_end = value.as_bool().unwrap_or(false);
        }
        "on_live_start_command" => {
            runtime.config.on_live_start_command = value.as_str().unwrap_or("").to_string();
        }
        "on_live_stop_command" => {
            runtime.config.on_live_stop_command = value.as_str().unwrap_or("").to_string();
        }
        "force_custom_push_url" => {
            runtime.config.force_custom_push_url = value.as_bool().unwrap_or(true);
        }
        "custom_push_url" => {
            runtime.config.custom_push_url = value.as_str().unwrap_or("").trim().to_string();
        }
        "ws_server_enabled" => {
            runtime.config.ws_server_enabled = value.as_bool().unwrap_or(false);
        }
        "ws_server_listen_addr" => {
            runtime.config.ws_server_listen_addr = value.as_str().unwrap_or("").trim().to_string();
        }
        "ws_server_auth_token" => {
            runtime.config.ws_server_auth_token = value.as_str().unwrap_or("").trim().to_string();
        }
        "ws_server_bypass_token_for_loopback" => {
            runtime.config.ws_server_bypass_token_for_loopback = value.as_bool().unwrap_or(true);
        }
        "locale" => {
            runtime.config.locale =
                normalize_locale_setting(value.as_str().unwrap_or("auto")).to_string();
        }
        "host_www" => {
            runtime.config.host_www = value.as_str().unwrap_or("").trim().to_string();
        }
        "host_api" => {
            runtime.config.host_api = value.as_str().unwrap_or("").trim().to_string();
        }
        "host_live_api" => {
            runtime.config.host_live_api = value.as_str().unwrap_or("").trim().to_string();
        }
        "host_passport" => {
            runtime.config.host_passport = value.as_str().unwrap_or("").trim().to_string();
        }
        "host_live_web" => {
            runtime.config.host_live_web = value.as_str().unwrap_or("").trim().to_string();
        }
        "cookie_domain" => {
            runtime.config.cookie_domain = value.as_str().unwrap_or("").trim().to_string();
        }
        "danmu_host" => {
            runtime.config.danmu_host = value.as_str().unwrap_or("").trim().to_string();
        }
        "danmu_wss_port" => {
            let parsed = value
                .as_u64()
                .or_else(|| {
                    value
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .and_then(|s| s.parse::<u64>().ok())
                })
                .unwrap_or(0);
            runtime.config.danmu_wss_port = if parsed <= 65535 { parsed } else { 0 };
        }
        "app_buvid" => {
            let trimmed = value.as_str().unwrap_or("").trim();
            runtime.config.app_buvid = if trimmed.is_empty() {
                openblive_bili::bili::generate_app_buvid()
            } else {
                trimmed.to_string()
            };
        }
        "app_key" => {
            runtime.config.app_key = value.as_str().unwrap_or("").trim().to_string();
        }
        "app_sec" => {
            runtime.config.app_sec = value.as_str().unwrap_or("").trim().to_string();
        }
        "http_user_agent" => {
            runtime.config.http_user_agent = value.as_str().unwrap_or("").trim().to_string();
        }
        "livehime_version_override" => {
            runtime.config.livehime_version_override =
                value.as_str().unwrap_or("").trim().to_string();
        }
        "livehime_build_override" => {
            runtime.config.livehime_build_override =
                value.as_str().unwrap_or("").trim().to_string();
        }
        "live_platform" => {
            runtime.config.live_platform = value.as_str().unwrap_or("").trim().to_string();
        }
        "prefer_stream_protocol" => {
            let mode = value.as_str().unwrap_or("rtmp").trim().to_ascii_lowercase();
            runtime.config.prefer_stream_protocol = match mode.as_str() {
                "srt_fallback_rtmp" => "srt_fallback_rtmp".to_string(),
                "srt_only" => "srt_only".to_string(),
                _ => "rtmp".to_string(),
            };
        }
        "filter_entry_effect" => {
            runtime.config.filter_entry_effect = value.as_bool().unwrap_or(true);
        }
        "filter_enter_msg" => {
            runtime.config.filter_enter_msg = value.as_bool().unwrap_or(false);
        }
        "filter_guard_status" => {
            runtime.config.filter_guard_status = value.as_bool().unwrap_or(true);
        }
        "filter_follow_share_msg" => {
            runtime.config.filter_follow_share_msg = value.as_bool().unwrap_or(false);
        }
        "tts_enabled" => {
            runtime.config.tts_enabled = value.as_bool().unwrap_or(false);
        }
        "tts_voice" => {
            runtime.config.tts_voice = value
                .as_str()
                .unwrap_or(DEFAULT_TTS_VOICE)
                .trim()
                .to_string();
        }
        "tts_rate" => {
            runtime.config.tts_rate = value.as_str().unwrap_or("+0%").trim().to_string();
        }
        "tts_pitch" => {
            runtime.config.tts_pitch = value.as_str().unwrap_or("+0Hz").trim().to_string();
        }
        "tts_volume" => {
            let next_volume = value
                .as_u64()
                .and_then(|raw| u8::try_from(raw).ok())
                .unwrap_or(100);
            runtime.config.tts_volume = next_volume.min(100);
        }
        "tts_device" => {
            runtime.config.tts_device = value.as_str().unwrap_or("default").trim().to_string();
        }
        "tts_read_danmu" => {
            runtime.config.tts_read_danmu = value.as_bool().unwrap_or(true);
        }
        "tts_read_gift" => {
            runtime.config.tts_read_gift = value.as_bool().unwrap_or(true);
        }
        "tts_read_superchat" => {
            runtime.config.tts_read_superchat = value.as_bool().unwrap_or(true);
        }
        "tts_read_interact" => {
            runtime.config.tts_read_interact = value.as_bool().unwrap_or(false);
        }
        "tts_priority_queue_enabled" => {
            runtime.config.tts_priority_queue_enabled = value.as_bool().unwrap_or(true);
        }
        "tts_auto_priority_mode" => {
            runtime.config.tts_auto_priority_mode = value.as_bool().unwrap_or(false);
        }
        "tts_high_freq_threshold" => {
            let next_val = value
                .as_u64()
                .and_then(|raw| u32::try_from(raw).ok())
                .unwrap_or(3);
            runtime.config.tts_high_freq_threshold = next_val.clamp(1, 60);
        }
        "tts_priority_guard" => {
            runtime.config.tts_priority_guard = value.as_bool().unwrap_or(true);
        }
        "tts_priority_gift" => {
            runtime.config.tts_priority_gift = value.as_bool().unwrap_or(true);
        }
        "tts_priority_superchat" => {
            runtime.config.tts_priority_superchat = value.as_bool().unwrap_or(true);
        }
        "tts_priority_high_rank" => {
            runtime.config.tts_priority_high_rank = value.as_bool().unwrap_or(true);
        }
        _ => return Err("i18n.system.error.unknown_config_key".into()),
    }

    Ok(())
}

pub async fn ensure_obs_ws_keepalive_task(state: AppState) {
    let should_spawn = {
        let mut runtime = state.runtime.lock().await;
        let mode = normalize_live_control_mode(&runtime.config.live_control_mode);
        if mode != "obs_ws" {
            if let Some(task) = runtime.obs_ws_keepalive_task.take() {
                task.abort();
            }
            runtime.obs_ws_connected = false;
            runtime.obs_ws_last_error = "i18n.system.obs_ws_not_enabled".to_string();
            runtime.obs_ws_last_checked_at = jiff::Timestamp::now().as_second();
            false
        } else {
            runtime.obs_ws_keepalive_task.is_none()
        }
    };

    if !should_spawn {
        return;
    }

    let state_for_task = state.clone();
    let handle = tokio::spawn(async move {
        loop {
            let (mode, url, password) = {
                let runtime = state_for_task.runtime.lock().await;
                (
                    normalize_live_control_mode(&runtime.config.live_control_mode).to_string(),
                    runtime.config.obs_ws_url.clone(),
                    runtime.config.obs_ws_password.clone(),
                )
            };

            if mode != "obs_ws" {
                let mut runtime = state_for_task.runtime.lock().await;
                runtime.obs_ws_connected = false;
                runtime.obs_ws_last_error = "i18n.system.obs_ws_not_enabled".to_string();
                runtime.obs_ws_last_checked_at = jiff::Timestamp::now().as_second();
                runtime.obs_ws_keepalive_task = None;
                break;
            }

            let result = obs_ws_probe(&url, &password).await;
            let mut runtime = state_for_task.runtime.lock().await;
            runtime.obs_ws_last_checked_at = jiff::Timestamp::now().as_second();
            match result {
                Ok(()) => {
                    runtime.obs_ws_connected = true;
                    runtime.obs_ws_last_error.clear();
                }
                Err(error) => {
                    runtime.obs_ws_connected = false;
                    runtime.obs_ws_last_error = error;
                }
            }
            drop(runtime);

            tokio::time::sleep(Duration::from_secs(OBS_KEEPALIVE_INTERVAL_SECS)).await;
        }
    });

    let mut runtime = state.runtime.lock().await;
    runtime.obs_ws_keepalive_task = Some(handle);
}

pub async fn get_session(state: &AppState) -> CmdResult {
    let runtime = state.runtime.lock().await;
    Ok(wrap_ok(
        serde_json::to_value(runtime.session.clone()).unwrap(),
    ))
}

pub async fn get_app_config(state: &AppState, has_tray: bool) -> CmdResult {
    ensure_obs_ws_keepalive_task(state.clone()).await;
    let runtime = state.runtime.lock().await;
    let mut value = serde_json::to_value(&runtime.config).unwrap_or_else(|_| json!({}));
    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "danmu_overlay_opacity".to_string(),
            json!(normalize_danmu_overlay_opacity(
                runtime.config.danmu_overlay_opacity
            )),
        );
        obj.insert("is_win32".to_string(), json!(cfg!(target_os = "windows")));
        obj.insert("is_macos".to_string(), json!(cfg!(target_os = "macos")));
        obj.insert("has_tray".to_string(), json!(has_tray));
    }
    Ok(wrap_ok(value))
}

pub fn generate_http_user_agent() -> CmdResult {
    Ok(wrap_ok(json!({
        "user_agent": endpoints::generate_system_http_user_agent()
    })))
}

pub async fn set_app_config(
    host: &Arc<dyn RuntimeHost>,
    state: &AppState,
    req: AppConfigReq,
) -> CmdResult {
    let mut runtime = state.runtime.lock().await;
    apply_app_config_value(&mut runtime, req.key.as_str(), &req.value)?;
    endpoints::set_runtime_overrides_from_config(&runtime.config);
    runtime.config.obs_ws_enabled = runtime.config.live_control_mode == "obs_ws";
    save_config(&state.config_path, &runtime.config, &state.master_key);
    let should_warmup_tts = req.key == "tts_enabled" && runtime.config.tts_enabled;
    drop(runtime);
    if should_warmup_tts {
        openblive_tts::warmup_tts();
    }
    ensure_obs_ws_keepalive_task(state.clone()).await;
    crate::ws_server::sync_ws_server_from_config(Arc::clone(host), state).await;
    Ok(wrap_ok(json!({})))
}

pub async fn set_app_configs(
    host: &Arc<dyn RuntimeHost>,
    state: &AppState,
    req: AppConfigsReq,
) -> CmdResult {
    let mut runtime = state.runtime.lock().await;
    for (key, value) in req.values.iter() {
        apply_app_config_value(&mut runtime, key.as_str(), value)?;
    }
    endpoints::set_runtime_overrides_from_config(&runtime.config);
    runtime.config.obs_ws_enabled = runtime.config.live_control_mode == "obs_ws";
    save_config(&state.config_path, &runtime.config, &state.master_key);
    let should_warmup_tts =
        req.values.contains_key("tts_enabled") && runtime.config.tts_enabled;
    drop(runtime);
    if should_warmup_tts {
        openblive_tts::warmup_tts();
    }
    ensure_obs_ws_keepalive_task(state.clone()).await;
    crate::ws_server::sync_ws_server_from_config(Arc::clone(host), state).await;
    Ok(wrap_ok(json!({})))
}

pub async fn get_linkage_status(state: &AppState) -> serde_json::Value {
    ensure_obs_ws_keepalive_task(state.clone()).await;
    let runtime = state.runtime.lock().await;
    let mode = normalize_live_control_mode(&runtime.config.live_control_mode);
    let command_start = runtime.config.on_live_start_command.trim().to_string();
    let command_stop = runtime.config.on_live_stop_command.trim().to_string();
    let command_ready = !command_start.is_empty();

    json!({
        "mode": mode,
        "obs_ws": {
            "connected": runtime.obs_ws_connected,
            "last_error": runtime.obs_ws_last_error,
            "last_checked_at": runtime.obs_ws_last_checked_at,
            "url": runtime.config.obs_ws_url
        },
        "command": {
            "start_configured": command_ready,
            "stop_configured": !command_stop.is_empty(),
            "template_preview": command_start
        }
    })
}

pub fn render_qrcode(req: QrRenderReq) -> CmdResult {
    let content = req.content.trim().to_string();
    let image_src = render_qr_data_url(&content, req.width, req.margin)?;
    Ok(wrap_ok(json!({
        "content": content,
        "image_src": image_src
    })))
}

pub async fn get_app_logs(state: &AppState) -> CmdResult {
    let runtime = state.runtime.lock().await;
    Ok(wrap_ok(json!(runtime.app_logs.clone())))
}

pub async fn clear_app_logs(state: &AppState) -> CmdResult {
    let mut runtime = state.runtime.lock().await;
    runtime.app_logs.clear();
    Ok(wrap_ok(json!({})))
}
