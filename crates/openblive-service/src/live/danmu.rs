use crate::state::{AppState, RuntimeState};
use crate::state_event::{emit_runtime_snapshot, emit_studio_state_event};
use openblive_core::constants::CmdResult;
use openblive_core::host::RuntimeHost;
use openblive_danmu::history::fetch_recent_danmu_messages;
use openblive_danmu::monitor::{run_danmu_monitor_loop, DanmuMonitorParams};
use openblive_danmu::DanmuPipelineContext;
use serde_json::json;
use std::sync::Arc;

pub(crate) async fn fetch_recent_danmu_messages_inner(
    state: &AppState,
) -> Result<Vec<serde_json::Value>, String> {
    let (room_id, cookie, anchor_uid, config_path, client) = {
        let runtime = state.runtime.lock().await;
        let Some(uid) = runtime.config.current_uid.clone() else {
            return Err("i18n.common.not_logged_in".to_string());
        };
        let Some(user) = runtime.config.users.get(&uid) else {
            return Err("i18n.common.not_logged_in".to_string());
        };
        let anchor_uid = runtime.session.uid.max(uid.parse::<u64>().unwrap_or(0));
        let room_id = if user.room_id.trim().is_empty() {
            runtime.session.room_id.clone()
        } else {
            user.room_id.clone()
        };
        if room_id.trim().is_empty() {
            return Err("i18n.live.error.room_id_missing".to_string());
        }
        if user.cookie.trim().is_empty() {
            return Err("i18n.account.error.local_credential_empty".to_string());
        }
        (
            room_id,
            user.cookie.clone(),
            anchor_uid,
            state.config_path.clone(),
            state.client.clone(),
        )
    };

    fetch_recent_danmu_messages(&client, &config_path, &room_id, &cookie, anchor_uid).await
}

struct DanmuTaskGuard {
    host: Arc<dyn RuntimeHost>,
    state: AppState,
    task_id: u64,
}

fn clear_danmu_task_if_current(runtime: &mut RuntimeState, task_id: u64) -> bool {
    if runtime.danmu_task_id != task_id {
        return false;
    }
    runtime.danmu_task = None;
    true
}

impl Drop for DanmuTaskGuard {
    fn drop(&mut self) {
        let host = Arc::clone(&self.host);
        let state = self.state.clone();
        let task_id = self.task_id;
        tokio::spawn(async move {
            let should_emit_snapshot = {
                let mut runtime = state.runtime.lock().await;
                clear_danmu_task_if_current(&mut runtime, task_id)
            };
            if should_emit_snapshot {
                emit_runtime_snapshot(host.as_ref(), &state, "danmu.cleanup").await;
            }
        });
    }
}

pub(crate) async fn start_danmu_monitor_inner(
    host: &Arc<dyn RuntimeHost>,
    state: &AppState,
) -> CmdResult {
    let mut runtime = state.runtime.lock().await;
    if runtime
        .danmu_task
        .as_ref()
        .map(|task| task.is_finished())
        .unwrap_or(false)
    {
        runtime.danmu_task = None;
    }
    if runtime.danmu_task.is_some() {
        return Ok(json!({
            "started": false,
            "msg": "i18n.live.danmu_monitor_already_running"
        }));
    }

    runtime.danmu_task_id += 1;
    let current_task_id = runtime.danmu_task_id;

    let room_id = runtime.session.room_id.clone();
    let uid = runtime.session.uid;
    if room_id.is_empty() {
        return Err("i18n.common.not_logged_in".into());
    }
    let buvid = runtime
        .config
        .current_uid
        .as_ref()
        .and_then(|current_uid| runtime.config.users.get(current_uid))
        .and_then(|user| openblive_bili::client::parse_cookie_value(&user.cookie, "buvid3"))
        .unwrap_or_default();
    let client = state.client.clone();

    let state_for_cfg = state.clone();
    let state_for_ws = state.clone();
    let state_for_live_end = state.clone();
    let host_for_live_end = Arc::clone(host);
    let pipeline = Arc::new(DanmuPipelineContext {
        host: Arc::clone(host),
        client: client.clone(),
        config_path: state.config_path.clone(),
        config_provider: Arc::new(move || {
            state_for_cfg
                .runtime
                .try_lock()
                .ok()
                .map(|guard| guard.config.clone())
        }),
        on_message: Arc::new(move |message| {
            state_for_ws.broadcast_danmu_message(message);
            let cmd = message.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
            if cmd == "CUT_OFF" || cmd == "CUT_OFF_V2" {
                let reason = message
                    .get("content")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let host_task = Arc::clone(&host_for_live_end);
                let state_task = state_for_live_end.clone();
                tokio::spawn(async move {
                    super::flow::record_live_ended_event(
                        Some(host_task),
                        &state_task,
                        "cut_off",
                        reason,
                        false,
                    )
                    .await;
                });
            } else if cmd == "PREPARING" {
                let content = message
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if content != "i18n.live.event.preparing_round" {
                    let host_task = Arc::clone(&host_for_live_end);
                    let state_task = state_for_live_end.clone();
                    tokio::spawn(async move {
                        super::flow::record_live_ended_event(
                            Some(host_task),
                            &state_task,
                            "remote_stop",
                            None,
                            true,
                        )
                        .await;
                    });
                }
            }
        }),
    });

    let host_for_reenter = Arc::clone(host);
    let on_reenter = Arc::new(move |delay_secs: u64, reenter_host: &str, port: u64| {
        emit_studio_state_event(
            host_for_reenter.as_ref(),
            "danmu.reenter",
            "danmu.monitor",
            json!({
                "delay_secs": delay_secs,
                "host": reenter_host,
                "port": port,
            }),
        );
    });

    let host_for_guard = Arc::clone(host);
    let state_for_guard = state.clone();
    let tts_enabled = runtime.config.tts_enabled;
    runtime.danmu_task = Some(tokio::spawn(async move {
        let _guard = DanmuTaskGuard {
            host: host_for_guard,
            state: state_for_guard,
            task_id: current_task_id,
        };
        run_danmu_monitor_loop(DanmuMonitorParams {
            client,
            room_id,
            uid,
            buvid,
            pipeline,
            on_reenter,
        })
        .await;
    }));
    drop(runtime);

    if tts_enabled {
        openblive_tts::warmup_tts();
    }

    Ok(json!({
        "started": true,
        "msg": "i18n.live.danmu_monitor_started"
    }))
}

pub(crate) async fn stop_danmu_monitor_inner(state: &AppState) -> CmdResult {
    let mut runtime = state.runtime.lock().await;
    let mut stopped = false;
    if let Some(task) = runtime.danmu_task.take() {
        task.abort();
        stopped = true;
    }
    Ok(json!({
        "stopped": stopped,
        "msg": "i18n.live.danmu_monitor_stopped"
    }))
}

#[cfg(test)]
mod tests {
    use super::clear_danmu_task_if_current;
    use crate::state::RuntimeState;

    #[test]
    fn clear_danmu_task_only_when_task_id_matches() {
        let mut runtime = RuntimeState::default();
        runtime.danmu_task_id = 42;

        assert!(!clear_danmu_task_if_current(&mut runtime, 41));
        assert!(clear_danmu_task_if_current(&mut runtime, 42));
        assert!(runtime.danmu_task.is_none());
    }
}
