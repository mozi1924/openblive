use axum::routing::{get, post};
use axum::Router;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::handlers::{
    avatar_url_handler, chat_ws_handler, overlay_asset_handler, overlay_index_handler,
    raw_ws_handler, rest_action_path_handler, rest_action_post_handler,
    text_emoticon_mappings_handler,
};
use crate::net::resolve_bind_addr;
use crate::types::{WsServerParams, WsServerRuntimeState};

pub async fn run_ws_server(params: WsServerParams, mut shutdown_rx: oneshot::Receiver<()>) {
    let bind_addr = match resolve_bind_addr(&params.listen_addr).await {
        Ok(addr) => addr,
        Err(error) => {
            log::warn!("[ws-server] invalid listen address: {error}");
            return;
        }
    };

    let listener = match TcpListener::bind(bind_addr).await {
        Ok(listener) => listener,
        Err(error) => {
            log::warn!("[ws-server] bind failed on {bind_addr}: {error}");
            return;
        }
    };

    let shared_state = Arc::new(WsServerRuntimeState {
        auth_token: params.auth_token,
        bypass_token_for_loopback: params.bypass_token_for_loopback,
        danmu_tx: params.danmu_tx,
        client: params.client,
        config_path: params.config_path,
        resource_dirs: params.resource_dirs,
        backend: params.backend,
    });

    let router = Router::new()
        .route("/overlay", get(overlay_index_handler))
        .route("/overlay/{*path}", get(overlay_asset_handler))
        .route("/api/chat", get(chat_ws_handler))
        .route("/api/avatar_url", get(avatar_url_handler))
        .route(
            "/api/text_emoticon_mappings",
            get(text_emoticon_mappings_handler),
        )
        .route("/api/v1/action", post(rest_action_post_handler))
        .route(
            "/api/v1/action/{*action}",
            get(rest_action_path_handler).post(rest_action_path_handler),
        )
        .route("/ws", get(raw_ws_handler))
        .with_state(shared_state);

    log::info!("[ws-server] listening on http://{bind_addr}");

    let server = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    );

    tokio::select! {
        _ = &mut shutdown_rx => {
            log::info!("[ws-server] shutdown signal received");
        }
        result = server => {
            if let Err(error) = result {
                log::warn!("[ws-server] server exited with error: {error}");
            }
        }
    }
}
