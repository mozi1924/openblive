use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{self, Duration};

use crate::constants::{
    CHAT_DANMU_MAX_BUFFER, CHAT_HEARTBEAT_INTERVAL_SECS, COMPAT_DEFAULT_AVATAR_URL,
};
use crate::types::{CompatIncomingFrame, CompatSessionState, WsServerRuntimeState};
use crate::utils::now_unix_secs;

use openblive_bili::avatar;
use std::path::Path;

const COMPAT_WS_SEND_TIMEOUT_SECS: u64 = 15;

fn has_dedicated_danmu_id(payload: &Value) -> bool {
    payload
        .get("danmu_id_str")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|value| !value.is_empty() && value != "0")
}

fn should_send_recent_on_join(payload: &Value, is_reconnect: bool) -> bool {
    !is_reconnect || has_dedicated_danmu_id(payload)
}

fn resolve_compat_danmu_id(payload: &Value, fallback_prefix: &str) -> String {
    payload
        .get("danmu_id_str")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "0")
        .or_else(|| {
            payload
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .map(str::to_string)
        .unwrap_or_else(|| format!("{fallback_prefix}-{}", now_unix_secs()))
}

pub(crate) async fn compat_ws_session(socket: WebSocket, state: Arc<WsServerRuntimeState>) {
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Message>(CHAT_DANMU_MAX_BUFFER);
    let config_path = state.config_path.clone();

    let mut writer = tokio::spawn(async move {
        while let Some(message) = out_rx.recv().await {
            match time::timeout(
                Duration::from_secs(COMPAT_WS_SEND_TIMEOUT_SECS),
                ws_sender.send(message),
            )
            .await
            {
                Ok(Ok(())) => {}
                Ok(Err(_)) | Err(_) => break,
            }
        }
        let _ = ws_sender.close().await;
    });

    let joined_state = Arc::new(tokio::sync::Mutex::new(CompatSessionState::default()));
    let joined_state_for_pump = joined_state.clone();
    let mut danmu_rx = state.danmu_tx.subscribe();
    let out_tx_for_pump = out_tx.clone();
    let config_path_for_pump = config_path.clone();
    let mut pump = tokio::spawn(async move {
        let mut heartbeat = time::interval(Duration::from_secs(CHAT_HEARTBEAT_INTERVAL_SECS));
        heartbeat.set_missed_tick_behavior(time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = heartbeat.tick() => {
                    let frame = json!({"cmd": 0, "data": {}});
                    if out_tx_for_pump.send(Message::Text(frame.to_string().into())).await.is_err() {
                        break;
                    }
                }
                payload = danmu_rx.recv() => {
                    let payload = match payload {
                        Ok(value) => value,
                        Err(broadcast::error::RecvError::Lagged(skipped)) => {
                            log::warn!("[ws-server] compat session lagged by {skipped} messages");
                            continue;
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    };
                    let joined = {
                        let guard = joined_state_for_pump.lock().await;
                        guard.joined
                    };
                    if !joined {
                        continue;
                    }
                    if let Some(frame) = map_danmu_to_compat_frame(&payload, &config_path_for_pump) {
                        if out_tx_for_pump
                            .send(Message::Text(frame.to_string().into()))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
        }
    });

    let mut recent_backfill_task: Option<tokio::task::JoinHandle<()>> = None;

    loop {
        tokio::select! {
            _ = &mut writer => {
                break;
            }
            _ = &mut pump => {
                break;
            }
            maybe_message = ws_receiver.next() => {
                let Some(Ok(message)) = maybe_message else {
                    break;
                };
                let text = match message {
                    Message::Text(text) => text,
                    Message::Binary(bytes) => String::from_utf8_lossy(&bytes).into_owned().into(),
                    Message::Close(_) => break,
                    Message::Ping(_) | Message::Pong(_) => continue,
                };

                if let Ok(frame) = serde_json::from_str::<CompatIncomingFrame>(&text) {
                    if frame.cmd == 0 {
                        let heartbeat_reply = json!({"cmd": 0, "data": {}});
                        let _ = out_tx.try_send(Message::Text(heartbeat_reply.to_string().into()));
                    } else if frame.cmd == 1 {
                        let is_reconnect = frame
                            .data
                            .as_ref()
                            .and_then(|data| data.get("isReconnect"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let should_send_recent = {
                            let mut guard = joined_state.lock().await;
                            let should_send = !guard.joined;
                            guard.joined = true;
                            should_send
                        };
                        // roomId / roomKey / 身份码相关字段全部兼容接收，但忽略。
                        if should_send_recent {
                            let state_clone = Arc::clone(&state);
                            let out_tx_clone = out_tx.clone();
                            let config_path_clone = config_path.clone();
                            recent_backfill_task = Some(tokio::spawn(async move {
                                let recent_messages = state_clone.backend.fetch_recent_danmu().await;
                                for payload in recent_messages {
                                    if !should_send_recent_on_join(&payload, is_reconnect) {
                                        continue;
                                    }
                                    if let Some(frame) =
                                        map_danmu_to_compat_frame(&payload, &config_path_clone)
                                    {
                                        if out_tx_clone
                                            .send(Message::Text(frame.to_string().into()))
                                            .await
                                            .is_err()
                                        {
                                            break;
                                        }
                                    }
                                }
                            }));
                        }
                    }
                }
            }
        }
    }

    if let Some(task) = recent_backfill_task {
        task.abort();
    }
    pump.abort();
    writer.abort();
}

fn resolve_avatar_for_compat(config_path: &Path, uid: &str, raw_face: &str) -> String {
    let uid = uid.trim();
    let raw_face = raw_face.trim();

    if !uid.is_empty() {
        if let Some(cached) = avatar::load_cached_face_data_url(config_path, uid) {
            return cached;
        }
    }

    if !uid.is_empty() || !raw_face.is_empty() {
        let encoded_face = urlencoding::encode(raw_face);
        return format!("/api/avatar_url?uid={uid}&face={encoded_face}");
    }

    COMPAT_DEFAULT_AVATAR_URL.to_string()
}

fn map_danmu_to_compat_frame(payload: &Value, config_path: &Path) -> Option<Value> {
    let msg_type = payload.get("type")?.as_str().unwrap_or("");
    match msg_type {
        "danmu" => Some(json!({
            "cmd": 2,
            "data": build_compat_text_data(payload, config_path),
        })),
        "interact" => Some(json!({
            "cmd": 2,
            "data": build_compat_interact_text_data(payload, config_path),
        })),
        "gift" => Some(json!({
            "cmd": 3,
            "data": build_compat_gift_data(payload, config_path),
        })),
        "guard" => Some(json!({
            "cmd": 4,
            "data": build_compat_member_data(payload, config_path),
        })),
        "superchat" => Some(json!({
            "cmd": 5,
            "data": build_compat_super_chat_data(payload, config_path),
        })),
        "moderation" => {
            let deleted_ids = payload
                .get("deleted_ids")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if deleted_ids.is_empty() {
                None
            } else {
                Some(json!({
                    "cmd": 6,
                    "data": { "ids": deleted_ids },
                }))
            }
        }
        "recall" => {
            let target = payload
                .get("recall_target_id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|value| !value.trim().is_empty());
            if let Some(target) = target {
                Some(json!({
                    "cmd": 6,
                    "data": { "ids": [target] },
                }))
            } else {
                Some(json!({
                    "cmd": 2,
                    "data": build_compat_system_text_data(payload),
                }))
            }
        }
        _ => Some(json!({
            "cmd": 2,
            "data": build_compat_system_text_data(payload),
        })),
    }
}


fn build_compat_text_data(payload: &Value, config_path: &Path) -> Value {
    let raw_face = payload
        .get("sender_face")
        .and_then(Value::as_str)
        .unwrap_or("");
    let uid = payload
        .get("sender_uid")
        .and_then(Value::as_u64)
        .map(|value| value.to_string())
        .unwrap_or_default();
    let avatar = resolve_avatar_for_compat(config_path, &uid, raw_face);

    let sender = payload
        .get("sender")
        .and_then(Value::as_str)
        .unwrap_or("viewer")
        .to_string();
    let role = payload
        .get("sender_role")
        .and_then(Value::as_str)
        .unwrap_or("viewer");
    let author_type = match role {
        "anchor" => 3,
        "admin" => 2,
        "guard" => 1,
        _ => 0,
    };
    let sender_guard_level = payload
        .get("sender_guard_level")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let id = resolve_compat_danmu_id(payload, "compat");
    let content = payload
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let emoticon_url = payload
        .get("emoticon")
        .and_then(|value| value.get("url"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let content_type = if emoticon_url.is_some() { 1 } else { 0 };
    let content_type_params = emoticon_url
        .map(|url| json!([url]))
        .unwrap_or_else(|| json!([]));

    json!([
        avatar,
        now_unix_secs(),
        sender,
        author_type,
        content,
        sender_guard_level,
        0,
        1,
        0,
        1,
        0,
        id,
        "",
        content_type,
        content_type_params,
        [],
        uid,
        "",
        0,
    ])
}

fn build_compat_interact_text_data(payload: &Value, config_path: &Path) -> Value {
    let raw_face = payload
        .get("sender_face")
        .and_then(Value::as_str)
        .unwrap_or("");
    let uid = payload
        .get("sender_uid")
        .and_then(Value::as_u64)
        .map(|value| value.to_string())
        .unwrap_or_default();
    let avatar = resolve_avatar_for_compat(config_path, &uid, raw_face);

    let sender = payload
        .get("sender")
        .and_then(Value::as_str)
        .unwrap_or("i18n.live.event.fallback.viewer")
        .to_string();
    let role = payload
        .get("sender_role")
        .and_then(Value::as_str)
        .unwrap_or("viewer");
    let author_type = match role {
        "anchor" => 3,
        "admin" | "system" => 2,
        "guard" => 1,
        _ => 0,
    };
    let sender_guard_level = payload
        .get("sender_guard_level")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let id = payload
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("compat-interact-{}", now_unix_secs()));
    let mut content = payload
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let sender_prefix = format!("{sender} ");
    if content.starts_with(&sender_prefix) {
        content = content[sender_prefix.len()..].to_string();
    }

    json!([
        avatar,
        now_unix_secs(),
        sender,
        author_type,
        content,
        sender_guard_level,
        0,
        1,
        0,
        1,
        0,
        id,
        "",
        0,
        [],
        [],
        uid,
        "",
        0,
    ])
}

fn build_compat_system_text_data(payload: &Value) -> Value {
    json!([
        COMPAT_DEFAULT_AVATAR_URL,
        now_unix_secs(),
        payload
            .get("sender")
            .and_then(Value::as_str)
            .unwrap_or("openblive"),
        2,
        payload.get("content").and_then(Value::as_str).unwrap_or(""),
        0,
        0,
        60,
        0,
        1,
        0,
        payload.get("id").and_then(Value::as_str).unwrap_or(""),
        "",
        0,
        [],
        [],
        "",
        "",
        0,
    ])
}

fn build_compat_gift_data(payload: &Value, config_path: &Path) -> Value {
    let raw_face = payload
        .get("sender_face")
        .and_then(Value::as_str)
        .unwrap_or("");
    let uid = payload
        .get("sender_uid")
        .and_then(Value::as_u64)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let avatar = resolve_avatar_for_compat(config_path, &uid, raw_face);

    let total_coin = payload
        .get("gift_total_coin")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let is_paid = payload
        .get("gift_coin_type")
        .and_then(Value::as_str)
        .map(|kind| kind.eq_ignore_ascii_case("gold"))
        .unwrap_or(true);
    json!({
        "id": payload.get("id").and_then(Value::as_str).unwrap_or(""),
        "avatarUrl": avatar,
        "timestamp": now_unix_secs(),
        "authorName": payload.get("sender").and_then(Value::as_str).unwrap_or("viewer"),
        "totalCoin": if is_paid { total_coin } else { 0 },
        "totalFreeCoin": if is_paid { 0 } else { total_coin },
        "giftName": payload.get("gift_name").and_then(Value::as_str).unwrap_or("Gift"),
        "num": payload.get("gift_count").and_then(Value::as_i64).unwrap_or(1),
        "giftId": 0,
        "giftIconUrl": "",
        "uid": uid,
        "privilegeType": payload.get("sender_guard_level").and_then(Value::as_i64).unwrap_or(0),
        "medalLevel": 0,
        "medalName": "",
    })
}

fn build_compat_member_data(payload: &Value, config_path: &Path) -> Value {
    let raw_face = payload
        .get("sender_face")
        .and_then(Value::as_str)
        .unwrap_or("");
    let uid = payload
        .get("sender_uid")
        .and_then(Value::as_u64)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let avatar = resolve_avatar_for_compat(config_path, &uid, raw_face);

    let num = payload
        .get("gift_count")
        .and_then(Value::as_i64)
        .unwrap_or(1)
        .max(1);
    let total_coin = payload
        .get("gift_total_coin")
        .and_then(Value::as_i64)
        .unwrap_or(0);

    json!({
        "id": payload.get("id").and_then(Value::as_str).unwrap_or(""),
        "avatarUrl": avatar,
        "timestamp": now_unix_secs(),
        "authorName": payload.get("sender").and_then(Value::as_str).unwrap_or("viewer"),
        "uid": uid,
        "privilegeType": payload.get("sender_guard_level").and_then(Value::as_i64).unwrap_or(0),
        "num": num,
        "unit": "月",
        "total_coin": total_coin,
        "medalLevel": 0,
        "medalName": "",
    })
}

fn build_compat_super_chat_data(payload: &Value, config_path: &Path) -> Value {
    let raw_face = payload
        .get("sender_face")
        .and_then(Value::as_str)
        .unwrap_or("");
    let uid = payload
        .get("sender_uid")
        .and_then(Value::as_u64)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let avatar = resolve_avatar_for_compat(config_path, &uid, raw_face);

    json!({
        "id": payload.get("superchat_id").and_then(Value::as_i64).map(|v| v.to_string()).unwrap_or_else(|| payload.get("id").and_then(Value::as_str).unwrap_or("").to_string()),
        "avatarUrl": avatar,
        "timestamp": now_unix_secs(),
        "authorName": payload.get("sender").and_then(Value::as_str).unwrap_or("viewer"),
        "price": payload.get("superchat_price").and_then(Value::as_i64).unwrap_or(0),
        "content": payload.get("content").and_then(Value::as_str).unwrap_or(""),
        "translation": "",
        "uid": uid,
        "privilegeType": payload.get("sender_guard_level").and_then(Value::as_i64).unwrap_or(0),
        "medalLevel": 0,
        "medalName": "",
    })
}

#[cfg(test)]
mod tests {
    use super::{
        build_compat_text_data, has_dedicated_danmu_id, should_send_recent_on_join,
    };
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn build_compat_text_data_prefers_danmu_id_str_for_live_and_history() {
        let live_payload = json!({
            "id": "local-random-id-123",
            "danmu_id_str": "bili-dm-998877",
            "sender": "alice",
            "sender_uid": 42,
            "content": "hello"
        });
        let history_payload = json!({
            "id": "bili-dm-998877",
            "danmu_id_str": "bili-dm-998877",
            "sender": "alice",
            "sender_uid": 42,
            "content": "hello",
            "history": true
        });

        let live_compat = build_compat_text_data(&live_payload, Path::new("test.json"));
        let history_compat = build_compat_text_data(&history_payload, Path::new("test.json"));

        assert_eq!(live_compat[11].as_str(), Some("bili-dm-998877"));
        assert_eq!(history_compat[11].as_str(), Some("bili-dm-998877"));
    }

    #[test]
    fn build_compat_text_data_falls_back_when_danmu_id_str_missing_or_zero() {
        let payload = json!({
            "id": "local-fallback-1",
            "danmu_id_str": "0",
            "sender": "bob",
            "content": "hi"
        });
        let compat = build_compat_text_data(&payload, Path::new("test.json"));
        assert_eq!(compat[11].as_str(), Some("local-fallback-1"));
        assert!(!has_dedicated_danmu_id(&payload));
    }

    #[test]
    fn should_send_recent_on_join_filters_unidentified_history_only_on_reconnect() {
        let identified = json!({
            "id": "bili-dm-1",
            "danmu_id_str": "bili-dm-1",
            "content": "test",
            "history": true
        });
        let unidentified = json!({
            "id": "history-room-42-0",
            "danmu_id_str": null,
            "content": "test",
            "history": true
        });

        assert!(should_send_recent_on_join(&identified, false));
        assert!(should_send_recent_on_join(&unidentified, false));
        assert!(should_send_recent_on_join(&identified, true));
        assert!(!should_send_recent_on_join(&unidentified, true));
    }
}

