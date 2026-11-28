use crate::state::AppState;
use openblive_core::host::RuntimeHost;
use openblive_ws_server::{
    normalize_listen_addr, run_ws_server, BoxFuture, WsServerBackend, WsServerConfig,
    WsServerParams,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::{broadcast, oneshot};

pub mod action;

struct ServiceWsBackend {
    host: Arc<dyn RuntimeHost>,
    state: AppState,
}

impl WsServerBackend for ServiceWsBackend {
    fn dispatch_action<'a>(
        &'a self,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, Result<Value, String>> {
        let host = Arc::clone(&self.host);
        let state = self.state.clone();
        let action = action.to_string();
        Box::pin(async move { action::dispatch_action(&host, &state, &action, params).await })
    }

    fn fetch_recent_danmu<'a>(&'a self) -> BoxFuture<'a, Vec<Value>> {
        let state = self.state.clone();
        Box::pin(async move {
            match crate::live::get_recent_danmu_for_ws(&state).await {
                Ok(payload) => payload
                    .get("data")
                    .and_then(|value| value.get("messages"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
                Err(error) => {
                    log::warn!("[ws-server] fetch recent danmu failed: {error}");
                    Vec::new()
                }
            }
        })
    }

    fn current_room_and_cookie<'a>(&'a self) -> BoxFuture<'a, Option<(String, String)>> {
        let state = self.state.clone();
        Box::pin(async move {
            let runtime = state.runtime.lock().await;
            let uid = runtime.config.current_uid.clone()?;
            let user = runtime.config.users.get(&uid)?;
            let room_id = if user.room_id.trim().is_empty() {
                runtime.session.room_id.clone()
            } else {
                user.room_id.clone()
            };
            if room_id.trim().is_empty() || user.cookie.trim().is_empty() {
                return None;
            }
            Some((room_id, user.cookie.clone()))
        })
    }
}

pub async fn sync_ws_server_from_config(host: Arc<dyn RuntimeHost>, state: &AppState) {
    let config = {
        let runtime = state.runtime.lock().await;
        WsServerConfig {
            enabled: runtime.config.ws_server_enabled,
            listen_addr: runtime.config.ws_server_listen_addr.clone(),
            auth_token: runtime.config.ws_server_auth_token.clone(),
            bypass_token_for_loopback: runtime.config.ws_server_bypass_token_for_loopback,
        }
    };

    let normalized_listen_addr = normalize_listen_addr(&config.listen_addr);
    let fingerprint = format!(
        "{}|{}|{}|{}",
        config.enabled, normalized_listen_addr, config.auth_token, config.bypass_token_for_loopback
    );

    let (should_start, should_stop) = {
        let runtime = state.runtime.lock().await;

        if !config.enabled {
            (false, runtime.ws_server_task.is_some())
        } else {
            let running = runtime
                .ws_server_task
                .as_ref()
                .map(|task| !task.is_finished())
                .unwrap_or(false);
            let changed = runtime.ws_server_runtime_fingerprint != fingerprint;
            if running && !changed {
                return;
            }
            (true, running)
        }
    };

    if should_stop {
        stop_ws_server(state).await;
    }

    if should_start {
        start_ws_server(
            host,
            state,
            normalized_listen_addr,
            config.auth_token,
            config.bypass_token_for_loopback,
            fingerprint,
        )
        .await;
    }
}

async fn stop_ws_server(state: &AppState) {
    let (shutdown_tx, task) = {
        let mut runtime = state.runtime.lock().await;
        runtime.ws_server_runtime_fingerprint.clear();
        runtime.ws_server_danmu_tx = None;
        (
            runtime.ws_server_shutdown_tx.take(),
            runtime.ws_server_task.take(),
        )
    };

    if let Some(tx) = shutdown_tx {
        let _ = tx.send(());
    }

    if let Some(task) = task {
        task.abort();
    }
}

async fn start_ws_server(
    host: Arc<dyn RuntimeHost>,
    state: &AppState,
    listen_addr: String,
    auth_token: String,
    bypass_token_for_loopback: bool,
    fingerprint: String,
) {
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let (danmu_tx, _) = broadcast::channel::<Value>(1024);

    {
        let mut runtime = state.runtime.lock().await;
        runtime.ws_server_runtime_fingerprint = fingerprint;
        runtime.ws_server_shutdown_tx = Some(shutdown_tx);
        runtime.ws_server_danmu_tx = Some(danmu_tx.clone());
    }

    let resource_dirs = host.resource_dirs();
    let params = WsServerParams {
        listen_addr,
        auth_token,
        bypass_token_for_loopback,
        danmu_tx,
        client: state.client.clone(),
        config_path: state.config_path.clone(),
        resource_dirs,
        backend: Arc::new(ServiceWsBackend {
            host,
            state: state.clone(),
        }),
    };

    let task = tokio::spawn(async move {
        run_ws_server(params, shutdown_rx).await;
    });

    let mut runtime = state.runtime.lock().await;
    runtime.ws_server_task = Some(task);
}
