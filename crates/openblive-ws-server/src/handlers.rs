use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use openblive_bili::avatar;
use serde_json::json;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use crate::auth::is_authorized;
use crate::compat::compat_ws_session;
use crate::constants::COMPAT_DEFAULT_AVATAR_URL;
use crate::emoticon::fetch_text_emoticon_mappings;
use crate::overlay::{sanitize_overlay_subpath, serve_overlay_path};
use crate::raw::raw_ws_session;
use crate::types::{TokenQuery, WsServerRuntimeState};

pub(crate) async fn overlay_index_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    serve_overlay_path(&state.resource_dirs, Path::new("overlay/index.html"), true).await
}

pub(crate) async fn overlay_asset_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
    axum::extract::Path(path): axum::extract::Path<String>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    let clean = sanitize_overlay_subpath(path.as_str());
    if clean.is_empty() {
        return serve_overlay_path(&state.resource_dirs, Path::new("overlay/index.html"), true)
            .await;
    }
    let wants_spa_fallback = Path::new(&clean).extension().is_none();
    serve_overlay_path(
        &state.resource_dirs,
        Path::new("overlay").join(clean).as_path(),
        wants_spa_fallback,
    )
    .await
}

pub(crate) async fn chat_ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
) -> impl IntoResponse {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    ws.on_upgrade(move |socket| compat_ws_session(socket, state))
        .into_response()
}

pub(crate) async fn text_emoticon_mappings_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    let mappings = fetch_text_emoticon_mappings(&state).await;
    let mut response = Json(json!({ "textEmoticons": mappings })).into_response();
    response.headers_mut().insert(
        "cache-control",
        HeaderValue::from_static("private, max-age=60"),
    );
    response
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct AvatarUrlQuery {
    pub token: Option<String>,
    pub uid: Option<String>,
    #[allow(dead_code)]
    pub username: Option<String>,
    pub face: Option<String>,
}

pub(crate) async fn avatar_url_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<AvatarUrlQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    let uid = query.uid.as_deref().unwrap_or("").trim();
    let face = query.face.as_deref().unwrap_or("").trim();

    if !uid.is_empty() {
        if let Some(cached) = avatar::load_cached_face_data_url(&state.config_path, uid) {
            let mut resp = Json(json!({ "avatarUrl": cached })).into_response();
            resp.headers_mut().insert(
                "cache-control",
                HeaderValue::from_static("private, max-age=86400"),
            );
            return resp;
        }
    }

    let fallback_face = if face.is_empty() { None } else { Some(face) };
    if !uid.is_empty() || fallback_face.is_some() {
        if let Ok(Some(data_url)) = avatar::resolve_and_cache_face_data_url(
            &state.client,
            &state.config_path,
            uid,
            fallback_face,
        )
        .await
        {
            let mut resp = Json(json!({ "avatarUrl": data_url })).into_response();
            resp.headers_mut().insert(
                "cache-control",
                HeaderValue::from_static("private, max-age=86400"),
            );
            return resp;
        }
    }

    let mut resp = Json(json!({ "avatarUrl": COMPAT_DEFAULT_AVATAR_URL })).into_response();
    resp.headers_mut().insert(
        "cache-control",
        HeaderValue::from_static("private, max-age=86400"),
    );
    resp
}

pub(crate) async fn raw_ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
) -> impl IntoResponse {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
    }

    ws.on_upgrade(move |socket| raw_ws_session(socket, state))
        .into_response()
}

#[derive(serde::Deserialize, Default)]
pub(crate) struct RestActionBody {
    pub action: Option<String>,
    pub params: Option<serde_json::Value>,
}

pub(crate) async fn rest_action_post_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
    axum::extract::Json(body): axum::extract::Json<RestActionBody>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": { "code": "UNAUTHORIZED", "message": "unauthorized" } })),
        )
            .into_response();
    }

    let action_name = body.action.unwrap_or_default();
    if action_name.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": { "code": "BAD_REQUEST", "message": "action is required" } })),
        )
            .into_response();
    }

    let params = body.params.unwrap_or(serde_json::Value::Null);
    match state.backend.dispatch_action(&action_name, params).await {
        Ok(result) => Json(json!({ "ok": true, "result": result })).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": { "code": "ACTION_FAILED", "message": error } })),
        )
            .into_response(),
    }
}

pub(crate) async fn rest_action_path_handler(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TokenQuery>,
    State(state): State<Arc<WsServerRuntimeState>>,
    axum::extract::Path(action): axum::extract::Path<String>,
    body: Option<axum::extract::Json<serde_json::Value>>,
) -> Response {
    if !is_authorized(&headers, query.token.as_deref(), addr, &state) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": { "code": "UNAUTHORIZED", "message": "unauthorized" } })),
        )
            .into_response();
    }

    let params = body.map(|b| b.0).unwrap_or(serde_json::Value::Null);
    match state.backend.dispatch_action(&action, params).await {
        Ok(result) => Json(json!({ "ok": true, "result": result })).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": { "code": "ACTION_FAILED", "message": error } })),
        )
            .into_response(),
    }
}
