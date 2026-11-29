use openblive_bili::bili::generate_app_buvid;
use openblive_bili::client::BiliClient;
use openblive_core::config::{config_path, load_config, save_config};
use openblive_core::crypto::get_or_create_master_key;
use openblive_core::endpoints;
use openblive_core::models::{PersistConfig, SessionState};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, oneshot, Mutex};
use tokio::task::JoinHandle;

#[derive(Default)]
pub struct RuntimeState {
    pub session: SessionState,
    pub partition_map: HashMap<String, HashMap<String, u64>>,
    pub danmu_task: Option<JoinHandle<()>>,
    pub danmu_task_id: u64,
    pub obs_ws_keepalive_task: Option<JoinHandle<()>>,
    pub obs_ws_connected: bool,
    pub obs_ws_last_error: String,
    pub obs_ws_last_checked_at: i64,
    pub ws_server_task: Option<JoinHandle<()>>,
    pub ws_server_shutdown_tx: Option<oneshot::Sender<()>>,
    pub ws_server_runtime_fingerprint: String,
    pub ws_server_danmu_tx: Option<broadcast::Sender<serde_json::Value>>,
    pub app_logs: Vec<String>,
    pub config: PersistConfig,
    pub last_online_rank: Option<serde_json::Value>,
    pub local_live_transition_uid: Option<String>,
    pub local_live_transition_is_live: Option<bool>,
    pub local_live_transition_at: i64,
}

#[derive(Clone)]
pub struct AppState {
    pub client: BiliClient,
    pub runtime: Arc<Mutex<RuntimeState>>,
    pub auth_refresh_lock: Arc<Mutex<()>>,
    pub config_path: PathBuf,
    pub master_key: [u8; 32],
}

impl AppState {
    pub fn broadcast_danmu_message(&self, payload: &serde_json::Value) {
        let state = self.clone();
        let payload = payload.clone();
        tokio::spawn(async move {
            let tx = {
                let runtime = state.runtime.lock().await;
                runtime.ws_server_danmu_tx.clone()
            };
            if let Some(tx) = tx {
                let _ = tx.send(payload);
            }
        });
    }
}

pub fn restore_session_from_current(runtime: &mut RuntimeState, client: &BiliClient) {
    runtime.session = SessionState::default();
    runtime.local_live_transition_uid = None;
    runtime.local_live_transition_is_live = None;
    runtime.local_live_transition_at = 0;

    let Some(uid) = &runtime.config.current_uid else {
        return;
    };
    let Some(user) = runtime.config.users.get(uid) else {
        return;
    };
    if user.cookie.trim().is_empty() {
        return;
    }

    client.apply_cookie_header(&user.cookie);
    runtime.session.uid = user.uid.parse::<u64>().unwrap_or(0);
    runtime.session.room_id = user.room_id.clone();
    runtime.session.csrf = user.csrf.clone();
    runtime.session.current_area_id = user.last_area_id.parse::<u64>().ok();
    runtime.session.current_area_names = user.last_area_name.clone();
    runtime.session.current_tags = user.last_tags.clone();
    runtime.session.live_key = user.live_key.clone();
    runtime.session.sub_session_key = user.sub_session_key.clone();
}

pub fn bootstrap_app_state() -> AppState {
    let path = config_path();
    let master_key = get_or_create_master_key().expect("failed to load/create local master key");
    let mut cfg = load_config(&path, &master_key);
    if cfg.app_buvid.trim().is_empty() {
        cfg.app_buvid = generate_app_buvid();
        save_config(&path, &cfg, &master_key);
    }
    endpoints::set_runtime_overrides_from_config(&cfg);
    let client = BiliClient::new();
    let mut runtime = RuntimeState {
        config: cfg,
        ..Default::default()
    };
    restore_session_from_current(&mut runtime, &client);

    AppState {
        client,
        runtime: Arc::new(Mutex::new(runtime)),
        auth_refresh_lock: Arc::new(Mutex::new(())),
        config_path: path,
        master_key,
    }
}

#[cfg(test)]
mod tests {
    use super::{restore_session_from_current, RuntimeState};
    use openblive_bili::client::BiliClient;
    use openblive_core::models::UserRecord;

    #[test]
    fn restore_session_skips_when_cookie_empty() {
        let client = BiliClient::new();
        let mut runtime = RuntimeState::default();
        runtime.config.current_uid = Some("123".to_string());
        runtime.config.users.insert(
            "123".to_string(),
            UserRecord {
                uid: "123".to_string(),
                room_id: "999".to_string(),
                cookie: String::new(),
                live_key: Some("live_key_should_not_restore".to_string()),
                sub_session_key: Some("sub_key_should_not_restore".to_string()),
                ..Default::default()
            },
        );

        restore_session_from_current(&mut runtime, &client);
        assert_eq!(runtime.session.uid, 0);
        assert!(runtime.session.live_key.is_none());
        assert!(runtime.session.sub_session_key.is_none());
    }
}
