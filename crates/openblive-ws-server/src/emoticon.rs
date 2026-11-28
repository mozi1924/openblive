use openblive_bili::emoticon::parse_live_emoticon_packages;
use openblive_core::endpoints;
use serde_json::{json, Value};
use std::collections::HashSet;

use crate::types::WsServerRuntimeState;

pub(crate) async fn fetch_text_emoticon_mappings(state: &WsServerRuntimeState) -> Vec<Value> {
    let Some((room_id, cookie)) = state.backend.current_room_and_cookie().await else {
        return Vec::new();
    };
    if room_id.trim().is_empty() || cookie.trim().is_empty() {
        return Vec::new();
    }

    let value = match state
        .client
        .get_json_with_cookie(
            &endpoints::live_api("/xlive/web-ucenter/v2/emoticon/GetEmoticons"),
            &[("platform", "pc".to_string()), ("room_id", room_id)],
            &cookie,
        )
        .await
    {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };

    if value["code"].as_i64().unwrap_or(-1) != 0 {
        return Vec::new();
    }

    let packages =
        parse_live_emoticon_packages(&state.client, &state.config_path, &value).await;
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for package in packages {
        for emoticon in package.emoticons {
            if emoticon.text.trim().is_empty() || emoticon.url.trim().is_empty() {
                continue;
            }
            let dedup_key = format!("{}\u{1f}{}", emoticon.text, emoticon.url);
            if !seen.insert(dedup_key) {
                continue;
            }
            items.push(json!({
                "keyword": emoticon.text,
                "url": emoticon.url,
            }));
        }
    }
    items
}
