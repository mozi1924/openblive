use crate::{decode_and_emit, DanmuPipelineContext};
use futures_util::{SinkExt, StreamExt};
use openblive_bili::{bili::get_danmu_info, client::BiliClient};
use openblive_core::endpoints;
use rand::RngExt;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

const DANMU_RECONNECT_BASE_MS: u64 = 500;
const DANMU_RECONNECT_MAX_MS: u64 = 30_000;
const DANMU_RECONNECT_JITTER_MS: u64 = 500;
const DANMU_READ_TIMEOUT_SECS: u64 = 90;

#[derive(Clone)]
struct DanmuHost {
    host: String,
    port: u64,
}

fn extract_danmu_hosts(info: &serde_json::Value) -> Vec<DanmuHost> {
    let default_host = endpoints::danmu_default_host();
    let default_port = endpoints::danmu_default_wss_port();
    let mut hosts = info["data"]["host_list"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let host = item["host"].as_str().unwrap_or("").trim();
                    if host.is_empty() {
                        return None;
                    }
                    Some(DanmuHost {
                        host: host.to_string(),
                        port: item["wss_port"].as_u64().unwrap_or(default_port),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if hosts.is_empty() {
        hosts.push(DanmuHost {
            host: default_host,
            port: default_port,
        });
    }
    hosts
}

fn danmu_reconnect_delay(attempt: u32) -> Duration {
    let exp = attempt.min(8);
    let scale = 2u64.saturating_pow(exp);
    let base = DANMU_RECONNECT_BASE_MS.saturating_mul(scale);
    let capped = base.min(DANMU_RECONNECT_MAX_MS);
    let jitter = rand::rng().random_range(0..=DANMU_RECONNECT_JITTER_MS);
    Duration::from_millis(capped.saturating_add(jitter))
}

pub struct DanmuMonitorParams {
    pub client: BiliClient,
    pub room_id: String,
    pub uid: u64,
    pub buvid: String,
    pub pipeline: Arc<DanmuPipelineContext>,
    pub on_reenter: Arc<dyn Fn(u64, &str, u64) + Send + Sync>,
}

fn build_danmu_auth_payload(
    uid: u64,
    room_id: u64,
    token: &str,
    buvid: &str,
) -> serde_json::Value {
    let mut payload = json!({
        "uid": uid as i64,
        "roomid": room_id,
        "protover": 3,
        "platform": "web",
        "type": 2,
        "key": token
    });
    let trimmed_buvid = buvid.trim();
    if !trimmed_buvid.is_empty() {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("buvid".to_string(), json!(trimmed_buvid));
        }
    }
    payload
}

pub async fn run_danmu_monitor_loop(params: DanmuMonitorParams) {
    let DanmuMonitorParams {
        client,
        room_id,
        uid,
        buvid,
        pipeline,
        on_reenter,
    } = params;

    let mut attempt: u32 = 0;
    let mut host_cursor: usize = 0;
    loop {
        let info = match get_danmu_info(&client, &room_id).await {
            Ok(value) => value,
            Err(error) => {
                log::warn!("[danmu] get_danmu_info failed: {error}");
                let delay = danmu_reconnect_delay(attempt);
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(delay).await;
                continue;
            }
        };
        let token = info["data"]["token"].as_str().unwrap_or("").to_string();
        if token.trim().is_empty() {
            log::warn!("[danmu] missing token for room_id={room_id}");
            let delay = danmu_reconnect_delay(attempt);
            attempt = attempt.saturating_add(1);
            tokio::time::sleep(delay).await;
            continue;
        }
        let hosts = extract_danmu_hosts(&info);
        let host = hosts[host_cursor % hosts.len()].clone();
        host_cursor = (host_cursor + 1) % hosts.len();
        let ws_url = endpoints::danmu_wss(&host.host, host.port);
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        match tokio_tungstenite::connect_async(ws_url).await {
            Ok((ws, _)) => {
                let (mut write, mut read) = ws.split();
                let effective_buvid = openblive_bili::client::parse_cookie_value(
                    &client.cookie_header_for(&endpoints::api_origin()),
                    "buvid3",
                )
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| buvid.clone());
                let auth = build_danmu_auth_payload(
                    uid,
                    room_id.parse::<u64>().unwrap_or(0),
                    &token,
                    &effective_buvid,
                )
                .to_string();
                let mut auth_packet = vec![];
                auth_packet.extend_from_slice(&((16 + auth.len()) as u32).to_be_bytes());
                auth_packet.extend_from_slice(&(16u16).to_be_bytes());
                auth_packet.extend_from_slice(&(1u16).to_be_bytes());
                auth_packet.extend_from_slice(&(7u32).to_be_bytes());
                auth_packet.extend_from_slice(&(1u32).to_be_bytes());
                auth_packet.extend_from_slice(auth.as_bytes());
                if write.send(Message::Binary(auth_packet.into())).await.is_err() {
                    let delay = danmu_reconnect_delay(attempt);
                    attempt = attempt.saturating_add(1);
                    tokio::time::sleep(delay).await;
                    continue;
                }

                let mut heartbeat = tokio::spawn(async move {
                    loop {
                        let mut heartbeat_packet = vec![];
                        heartbeat_packet.extend_from_slice(&(16u32).to_be_bytes());
                        heartbeat_packet.extend_from_slice(&(16u16).to_be_bytes());
                        heartbeat_packet.extend_from_slice(&(1u16).to_be_bytes());
                        heartbeat_packet.extend_from_slice(&(2u32).to_be_bytes());
                        heartbeat_packet.extend_from_slice(&(1u32).to_be_bytes());
                        if write.send(Message::Binary(heartbeat_packet.into())).await.is_err() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(30)).await;
                    }
                });

                let mut reenter_delay_secs: Option<u64> = None;
                loop {
                    tokio::select! {
                        _ = &mut heartbeat => {
                            log::info!(
                                "[danmu] heartbeat exited on {}:{}, reconnecting",
                                host.host,
                                host.port
                            );
                            break;
                        }
                        incoming = tokio::time::timeout(
                            Duration::from_secs(DANMU_READ_TIMEOUT_SECS),
                            read.next(),
                        ) => {
                            match incoming {
                                Ok(Some(Ok(Message::Binary(data)))) => {
                                    if let Some(delay_secs) = decode_and_emit(&pipeline, &data) {
                                        reenter_delay_secs = Some(delay_secs);
                                        (on_reenter)(delay_secs, &host.host, host.port);
                                        log::info!(
                                            "[danmu] received REENTER_LIVE_ROOM, reconnect in {}s",
                                            delay_secs
                                        );
                                        break;
                                    }
                                }
                                Ok(Some(Ok(_))) => {}
                                Ok(Some(Err(error))) => {
                                    log::info!(
                                        "[danmu] read failed on {}:{}: {error}",
                                        host.host,
                                        host.port
                                    );
                                    break;
                                }
                                Ok(None) => {
                                    log::info!(
                                        "[danmu] stream closed on {}:{}",
                                        host.host,
                                        host.port
                                    );
                                    break;
                                }
                                Err(_) => {
                                    log::warn!(
                                        "[danmu] read timed out after {}s on {}:{}, reconnecting",
                                        DANMU_READ_TIMEOUT_SECS,
                                        host.host,
                                        host.port
                                    );
                                    break;
                                }
                            }
                        }
                    }
                }
                heartbeat.abort();
                if let Some(delay_secs) = reenter_delay_secs {
                    attempt = 0;
                    if delay_secs > 0 {
                        tokio::time::sleep(Duration::from_secs(delay_secs)).await;
                    }
                    continue;
                }
                let delay = danmu_reconnect_delay(attempt);
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(delay).await;
            }
            Err(error) => {
                log::info!(
                    "[danmu] connect failed on {}:{}: {error}",
                    host.host,
                    host.port
                );
                let delay = danmu_reconnect_delay(attempt);
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(delay).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build_danmu_auth_payload;

    #[test]
    fn build_danmu_auth_payload_includes_buvid_only_when_non_empty() {
        let with_buvid = build_danmu_auth_payload(12345, 67890, "tok", "B3-TEST-123");
        assert_eq!(with_buvid["uid"], 12345);
        assert_eq!(with_buvid["roomid"], 67890);
        assert_eq!(with_buvid["protover"], 3);
        assert_eq!(with_buvid["buvid"], "B3-TEST-123");

        let without_buvid = build_danmu_auth_payload(12345, 67890, "tok", "   ");
        assert!(without_buvid.get("buvid").is_none());
    }
}
