use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc};

use crate::constants::{RAW_DANMU_MAX_BUFFER, RAW_EVENT_DANMU};
use crate::types::{RawActionFrame, WsServerRuntimeState};
use crate::utils::now_unix_secs;

pub(crate) async fn raw_ws_session(socket: WebSocket, state: Arc<WsServerRuntimeState>) {
    let (mut ws_sender, mut ws_receiver) = socket.split();

    let (out_tx, mut out_rx) = mpsc::channel::<Message>(RAW_DANMU_MAX_BUFFER);
    let mut writer = tokio::spawn(async move {
        while let Some(message) = out_rx.recv().await {
            if ws_sender.send(message).await.is_err() {
                break;
            }
        }
    });

    let mut danmu_rx = state.danmu_tx.subscribe();
    let out_tx_for_events = out_tx.clone();
    let mut event_pump = tokio::spawn(async move {
        loop {
            let payload = match danmu_rx.recv().await {
                Ok(payload) => payload,
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    log::warn!("[ws-server] raw session lagged by {skipped} messages");
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => break,
            };
            let frame = json!({
                "event": RAW_EVENT_DANMU,
                "data": payload,
                "at": now_unix_secs(),
            });
            if out_tx_for_events
                .send(Message::Text(frame.to_string().into()))
                .await
                .is_err()
            {
                break;
            }
        }
    });

    let ready = json!({
        "event": "ready",
        "data": {
            "service": "openblive-ws",
            "version": 1,
        },
        "at": now_unix_secs(),
    });
    let _ = out_tx.send(Message::Text(ready.to_string().into())).await;
    let recent_messages = state.backend.fetch_recent_danmu().await;
    if !recent_messages.is_empty() {
        let frame = json!({
            "event": "danmu.recent",
            "data": {
                "messages": recent_messages,
            },
            "at": now_unix_secs(),
        });
        let _ = out_tx.send(Message::Text(frame.to_string().into())).await;
    }

    loop {
        tokio::select! {
            _ = &mut writer => {
                break;
            }
            _ = &mut event_pump => {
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

                let parsed = match serde_json::from_str::<RawActionFrame>(&text) {
                    Ok(parsed) => parsed,
                    Err(error) => {
                        let err_frame = json!({
                            "id": Value::Null,
                            "ok": false,
                            "error": {
                                "code": "BAD_REQUEST",
                                "message": format!("invalid json frame: {error}"),
                            }
                        });
                        if out_tx
                            .send(Message::Text(err_frame.to_string().into()))
                            .await
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                };

                let request_id = parsed.id.clone().unwrap_or(Value::Null);
                let result = state
                    .backend
                    .dispatch_action(parsed.action.as_str(), parsed.params)
                    .await;
                let response = match result {
                    Ok(result) => json!({
                        "id": request_id,
                        "ok": true,
                        "result": result,
                    }),
                    Err(error) => json!({
                        "id": request_id,
                        "ok": false,
                        "error": {
                            "code": "ACTION_FAILED",
                            "message": error,
                        }
                    }),
                };

                if out_tx
                    .send(Message::Text(response.to_string().into()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        }
    }

    event_pump.abort();
    writer.abort();
}
