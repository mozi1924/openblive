use chrono::{FixedOffset, NaiveDateTime, TimeZone};
use openblive_bili::{
    avatar,
    client::BiliClient,
    emoticon::{parse_live_emoticon_packages, LiveEmoticonResource},
};
use openblive_core::{endpoints, url::normalize_asset_url as normalize_history_asset_url};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

fn parse_history_created_at_ms(timeline: &str) -> Option<i64> {
    let naive = NaiveDateTime::parse_from_str(timeline, "%Y-%m-%d %H:%M:%S").ok()?;
    let offset = FixedOffset::east_opt(8 * 3600)?;
    let dt = offset.from_local_datetime(&naive).single()?;
    Some(dt.timestamp_millis())
}

fn normalize_history_time_text(timeline: &str) -> String {
    let trimmed = timeline.trim();
    if trimmed.len() >= 8 {
        return trimmed[trimmed.len() - 8..].to_string();
    }
    if trimmed.is_empty() {
        return chrono::Local::now().format("%H:%M:%S").to_string();
    }
    trimmed.to_string()
}

fn parse_i64_maybe(value: &serde_json::Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|num| i64::try_from(num).ok()))
        .or_else(|| value.as_str().and_then(|raw| raw.parse::<i64>().ok()))
}

fn parse_u64_maybe(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_i64().and_then(|num| u64::try_from(num).ok()))
        .or_else(|| value.as_str().and_then(|raw| raw.parse::<u64>().ok()))
}

fn history_sender_guard_level(entry: &serde_json::Value) -> i64 {
    if let Some(level) = entry.get("guard_level").and_then(parse_i64_maybe) {
        return level.max(0);
    }
    entry
        .get("medal")
        .and_then(serde_json::Value::as_array)
        .and_then(|value| value.get(10))
        .and_then(parse_i64_maybe)
        .unwrap_or(0)
        .max(0)
}

fn history_sender_role(
    entry: &serde_json::Value,
    sender_uid: Option<u64>,
    anchor_uid: u64,
) -> &'static str {
    if anchor_uid > 0 && sender_uid == Some(anchor_uid) {
        return "anchor";
    }
    let is_admin = entry.get("isadmin").and_then(parse_i64_maybe).unwrap_or(0) > 0;
    if is_admin {
        return "admin";
    }
    let guard_level = history_sender_guard_level(entry);
    if guard_level > 0 {
        return "guard";
    }
    "viewer"
}

fn map_history_entry_to_danmu(
    entry: &serde_json::Value,
    source: &str,
    index: usize,
    anchor_uid: u64,
) -> serde_json::Value {
    let timeline = entry
        .get("timeline")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let created_at_ms = parse_history_created_at_ms(&timeline);
    let sender_uid = entry.get("uid").and_then(parse_u64_maybe);
    let content = entry
        .get("text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    let sender = entry
        .get("nickname")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("i18n.live.event.fallback.anonymous_user")
        .to_string();
    let sender_name_color = entry
        .get("uname_color")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            if value.starts_with('#') {
                value.to_string()
            } else {
                format!("#{value}")
            }
        });
    let sender_face = entry
        .get("user")
        .and_then(|value| value.get("base"))
        .and_then(|value| value.get("face"))
        .and_then(serde_json::Value::as_str)
        .and_then(normalize_history_asset_url)
        .or_else(|| {
            entry
                .get("user")
                .and_then(|value| value.get("base"))
                .and_then(|value| value.get("origin_info"))
                .and_then(|value| value.get("face"))
                .and_then(serde_json::Value::as_str)
                .and_then(normalize_history_asset_url)
        });
    let danmu_id_str = entry
        .get("id_str")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let danmu_rnd = entry.get("rnd").and_then(parse_i64_maybe);
    let sender_guard_level = history_sender_guard_level(entry);
    let id = danmu_id_str.clone().unwrap_or_else(|| {
        if let Some(rnd) = danmu_rnd {
            format!("history-{source}-{rnd}")
        } else if let Some(uid) = sender_uid {
            format!("history-{source}-{uid}-{index}")
        } else {
            format!("history-{source}-{index}")
        }
    });

    json!({
        "id": id,
        "type": "danmu",
        "time": normalize_history_time_text(&timeline),
        "created_at_ms": created_at_ms,
        "sender": sender,
        "content": content,
        "sender_uid": sender_uid,
        "sender_role": history_sender_role(entry, sender_uid, anchor_uid),
        "sender_name_color": sender_name_color,
        "sender_guard_level": sender_guard_level,
        "sender_face": sender_face,
        "danmu_id_str": danmu_id_str,
        "danmu_rnd": danmu_rnd,
        "cmd": "HISTORY_DANMU",
        "history": true,
        "history_source": source,
    })
}

async fn fetch_history_emoticon_map(
    client: &BiliClient,
    config_path: &Path,
    room_id: &str,
    cookie: &str,
) -> HashMap<String, LiveEmoticonResource> {
    let value = match client
        .get_json_with_cookie(
            &endpoints::live_api("/xlive/web-ucenter/v2/emoticon/GetEmoticons"),
            &[
                ("platform", "pc".to_string()),
                ("room_id", room_id.to_string()),
            ],
            cookie,
        )
        .await
    {
        Ok(value) => value,
        Err(error) => {
            log::warn!("[history-danmu] fetch emoticons failed: {}", error);
            return HashMap::new();
        }
    };

    if value["code"].as_i64().unwrap_or(-1) != 0 {
        log::warn!(
            "[history-danmu] fetch emoticons code={} msg={}",
            value["code"].as_i64().unwrap_or(-1),
            value["message"].as_str().unwrap_or("")
        );
        return HashMap::new();
    }

    let packages = parse_live_emoticon_packages(client, config_path, &value).await;
    let mut emoticon_map = HashMap::new();
    for package in packages {
        for emoticon in package.emoticons {
            if !emoticon.text.trim().is_empty() && !emoticon.url.trim().is_empty() {
                emoticon_map.insert(emoticon.text.clone(), emoticon);
            }
        }
    }
    emoticon_map
}

fn build_history_segments(
    content: &str,
    emoticon_map: &HashMap<String, LiveEmoticonResource>,
) -> Option<Vec<serde_json::Value>> {
    if content.trim().is_empty() || emoticon_map.is_empty() {
        return None;
    }

    let mut segments = Vec::new();
    let mut cursor = 0usize;
    let mut matched = false;

    while let Some(start_offset) = content[cursor..].find('[') {
        let start = cursor + start_offset;
        let Some(end_offset) = content[start..].find(']') else {
            break;
        };
        let end = start + end_offset + 1;
        let token = &content[start..end];
        let Some(emoticon) = emoticon_map.get(token) else {
            cursor = start + 1;
            continue;
        };

        if start > cursor {
            segments.push(json!({
                "type": "text",
                "text": &content[cursor..start],
            }));
        }

        segments.push(json!({
            "type": "emoticon",
            "text": token,
            "emoticon": {
                "emoticon_id": emoticon.emoticon_id,
                "emoticon_unique": emoticon.emoticon_unique,
                "text": emoticon.text,
                "url": emoticon.url,
                "width": emoticon.width,
                "height": emoticon.height,
                "is_dynamic": emoticon.is_dynamic,
            }
        }));
        cursor = end;
        matched = true;
    }

    if !matched {
        return None;
    }

    if cursor < content.len() {
        segments.push(json!({
            "type": "text",
            "text": &content[cursor..],
        }));
    }

    Some(segments)
}

pub async fn fetch_recent_danmu_messages(
    client: &BiliClient,
    config_path: &Path,
    room_id: &str,
    cookie: &str,
    anchor_uid: u64,
) -> Result<Vec<serde_json::Value>, String> {
    let value = client
        .get_json_with_cookie(
            &endpoints::live_api("/xlive/web-room/v1/dM/gethistory"),
            &[("roomid", room_id.to_string())],
            cookie,
        )
        .await
        .map_err(|error| error.to_string())?;
    let code = value
        .get("code")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(-1);
    if code != 0 {
        let message = value
            .get("message")
            .and_then(serde_json::Value::as_str)
            .filter(|msg| !msg.trim().is_empty())
            .unwrap_or("i18n.live.error.fetch_recent_danmu_failed");
        return Err(message.to_string());
    }

    let history_emoticon_map =
        fetch_history_emoticon_map(client, config_path, room_id, cookie).await;

    let mut rows: Vec<(i64, serde_json::Value)> = Vec::new();
    let mut seq = 0usize;
    for source in ["admin", "room"] {
        let entries = value
            .get("data")
            .and_then(|data| data.get(source))
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        for entry in entries {
            let mapped = map_history_entry_to_danmu(&entry, source, seq, anchor_uid);
            let order_ts = mapped
                .get("created_at_ms")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(i64::MAX / 2 + seq as i64);
            rows.push((order_ts, mapped));
            seq += 1;
        }
    }

    if !history_emoticon_map.is_empty() {
        for (_, message) in &mut rows {
            let Some(content) = message.get("content").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if let Some(segments) = build_history_segments(content, &history_emoticon_map) {
                message["segments"] = serde_json::Value::Array(segments);
            }
        }
    }

    let avatar_requests = rows
        .iter()
        .filter_map(|(_, message)| {
            let uid = message
                .get("sender_uid")
                .and_then(serde_json::Value::as_u64)?;
            if uid == 0 {
                return None;
            }
            let uid_key = uid.to_string();
            let sender_face_hint = message
                .get("sender_face")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            Some((uid_key, sender_face_hint))
        })
        .collect::<HashMap<String, Option<String>>>();
    if !avatar_requests.is_empty() {
        if let Ok(resolved_faces) =
            avatar::resolve_and_cache_face_data_urls(client, config_path, &avatar_requests).await
        {
            for (_, message) in &mut rows {
                let Some(uid) = message
                    .get("sender_uid")
                    .and_then(serde_json::Value::as_u64)
                else {
                    continue;
                };
                let uid_key = uid.to_string();
                if let Some(face) = resolved_faces.get(&uid_key) {
                    message["sender_face"] = serde_json::Value::String(face.clone());
                }
            }
        }
    }

    rows.sort_by_key(|(order_ts, _)| *order_ts);
    Ok(rows.into_iter().map(|(_, value)| value).collect())
}

#[cfg(test)]
mod tests {
    use super::build_history_segments;
    use openblive_bili::emoticon::LiveEmoticonResource;
    use std::collections::HashMap;

    #[test]
    fn build_history_segments_splits_inline_emoticons() {
        let mut emoticon_map = HashMap::new();
        emoticon_map.insert(
            "[doge]".to_string(),
            LiveEmoticonResource {
                emoticon_id: 1,
                emoticon_unique: "emoji_1".to_string(),
                text: "[doge]".to_string(),
                label: "doge".to_string(),
                url: "data:image/png;base64,abc".to_string(),
                width: 32,
                height: 32,
                is_dynamic: false,
            },
        );

        let segments = build_history_segments("hello [doge] world", &emoticon_map)
            .expect("segments should be built");

        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0]["type"].as_str(), Some("text"));
        assert_eq!(segments[0]["text"].as_str(), Some("hello "));
        assert_eq!(segments[1]["type"].as_str(), Some("emoticon"));
        assert_eq!(segments[1]["text"].as_str(), Some("[doge]"));
        assert_eq!(
            segments[1]["emoticon"]["url"].as_str(),
            Some("data:image/png;base64,abc")
        );
        assert_eq!(segments[2]["text"].as_str(), Some(" world"));
    }
}
