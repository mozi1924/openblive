use crate::state::AppState;
use openblive_core::host::RuntimeHost;
use serde::Serialize;
use serde_json::{json, Value};

pub const STUDIO_STATE_EVENT_NAME: &str = "studio-state";
pub const TTS_PLAYBACK_EVENT_NAME: &str = "tts-playback";

#[derive(Clone, Serialize)]
pub struct StudioStateEvent {
    pub kind: String,
    pub source: String,
    pub at: i64,
    pub data: Value,
}

fn now_ts() -> i64 {
    jiff::Timestamp::now().as_second()
}

pub fn emit_studio_state_event(host: &dyn RuntimeHost, kind: &str, source: &str, data: Value) {
    let payload = StudioStateEvent {
        kind: kind.to_string(),
        source: source.to_string(),
        at: now_ts(),
        data,
    };
    if let Ok(value) = serde_json::to_value(payload) {
        host.emit_event(STUDIO_STATE_EVENT_NAME, value);
    }
}

pub async fn emit_runtime_snapshot(host: &dyn RuntimeHost, state: &AppState, source: &str) {
    let (
        session,
        danmu_running,
        obs_ws_connected,
        obs_ws_last_error,
        obs_ws_last_checked_at,
        last_online_rank,
    ) = {
        let runtime = state.runtime.lock().await;
        (
            runtime.session.clone(),
            runtime.danmu_task.is_some(),
            runtime.obs_ws_connected,
            runtime.obs_ws_last_error.clone(),
            runtime.obs_ws_last_checked_at,
            runtime.last_online_rank.clone(),
        )
    };

    let linkage = crate::system::get_linkage_status(state).await;

    emit_studio_state_event(
        host,
        "runtime.snapshot",
        source,
        json!({
            "session": session,
            "danmu_running": danmu_running,
            "obs_ws_connected": obs_ws_connected,
            "obs_ws_last_error": obs_ws_last_error,
            "obs_ws_last_checked_at": obs_ws_last_checked_at,
            "linkage_status": linkage,
            "online_rank": last_online_rank,
        }),
    );
}

pub fn emit_tts_playback_state(host: &dyn RuntimeHost, playing: bool, source: &str) {
    host.emit_event(
        TTS_PLAYBACK_EVENT_NAME,
        json!({
            "playing": playing,
            "source": source,
        }),
    );
}

pub fn emit_accounts_changed(host: &dyn RuntimeHost, source: &str) {
    emit_studio_state_event(host, "runtime.accounts_changed", source, json!({}));
}
