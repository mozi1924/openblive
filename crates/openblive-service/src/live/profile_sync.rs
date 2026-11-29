use super::client_version::resolve_live_client_version;
use super::common::{error_message, live_platform};
use super::profile::{
    apply_profile_state_from_remote, cover_review_from_audit_status, merge_remote_recent_areas,
    normalize_cover_url, split_tags,
};
use super::session::{
    apply_room_area_to_session, apply_room_status_to_session, mark_session_sync_state,
};
use crate::state::AppState;
use openblive_bili::bili::livehime_sign;
use openblive_bili::client::RequestProfile;
use openblive_core::config::save_config;
use openblive_core::constants::CmdResult;
use openblive_bili::cover_cache::{ensure_cover_data_url, load_cached_cover_data_url};
use openblive_core::endpoints;
use openblive_core::models::{SessionState, StopLiveSummaryRecord};
use openblive_core::response::wrap_ok;
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) async fn fetch_room_info_by_room_id(
    state: &AppState,
    room_id: &str,
    cookie_header: Option<&str>,
) -> Result<serde_json::Value, String> {
    let cookie = cookie_header.unwrap_or("");

    let value = state
        .client
        .get_json_with_cookie(
            &endpoints::live_api("/room/v1/Room/get_info"),
            &[("room_id", room_id.to_string())],
            cookie,
        )
        .await
        .map_err(|error| error.to_string())?;
    if value["code"].as_i64().unwrap_or(-1) != 0 {
        return Err(error_message(&value, "i18n.live.error.sync_status_failed"));
    }
    Ok(value["data"].clone())
}

async fn fetch_remote_recent_areas(
    state: &AppState,
    room_id: &str,
    cookie_header: &str,
) -> Vec<(String, String)> {
    let room_id = room_id.trim();
    if room_id.is_empty() || cookie_header.trim().is_empty() {
        return Vec::new();
    }
    let (version, build, _) = resolve_live_client_version(state, false).await;
    let ts = jiff::Timestamp::now().as_second().to_string();
    let mut base = BTreeMap::new();
    base.insert("roomid".into(), room_id.to_string());
    let signed = livehime_sign(&base, true, &version, build, &live_platform(), &ts);
    let pairs = signed
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect::<Vec<_>>();

    let Ok(value) = state
        .client
        .get_json_with_profile(
            &endpoints::live_api("/room/v1/Area/getMyChooseArea"),
            &pairs,
            cookie_header,
            RequestProfile::App,
        )
        .await
    else {
        return Vec::new();
    };
    if value["code"].as_i64().unwrap_or(-1) != 0 {
        return Vec::new();
    }

    value["data"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let parent = item["parent_name"].as_str().unwrap_or("").trim();
                    let child = item["name"].as_str().unwrap_or("").trim();
                    if parent.is_empty() || child.is_empty() {
                        None
                    } else {
                        Some((parent.to_string(), child.to_string()))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) async fn fetch_pre_live_info(
    state: &AppState,
    cookie_header: &str,
) -> Result<serde_json::Value, String> {
    let mut value = state
        .client
        .get_json_with_cookie(
            &endpoints::live_api("/xlive/app-blink/v1/preLive/PreLive"),
            &[
                ("cover", "true".to_string()),
                ("platform", "web".to_string()),
                ("mobi_app", "web".to_string()),
                ("build", "1".to_string()),
            ],
            cookie_header,
        )
        .await
        .map_err(|error| error.to_string())?;
    if value["code"].as_i64().unwrap_or(-1) != 0 {
        return Err(error_message(
            &value,
            "i18n.live.error.fetch_live_cover_failed",
        ));
    }
    if let Some(object) = value["data"]["cover"].as_object_mut() {
        let cover_url = object
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(normalize_cover_url)
            .unwrap_or_default();
        object.insert("url".into(), json!(cover_url));
    }
    Ok(value["data"].clone())
}

pub(crate) async fn fetch_room_news(
    state: &AppState,
    room_id: &str,
    uid: &str,
    cookie_header: &str,
) -> Result<serde_json::Value, String> {
    let room_id = room_id.trim();
    let uid = uid.trim();
    if room_id.is_empty() || uid.is_empty() {
        return Err("i18n.live.error.room_id_missing".to_string());
    }

    let value = state
        .client
        .get_json_with_cookie(
            &endpoints::live_api("/xlive/app-blink/v1/index/getRoomNews"),
            &[("room_id", room_id.to_string()), ("uid", uid.to_string())],
            cookie_header,
        )
        .await
        .map_err(|error| error.to_string())?;
    if value["code"].as_i64().unwrap_or(-1) != 0 {
        return Err(error_message(&value, "i18n.live.error.sync_status_failed"));
    }
    Ok(value["data"].clone())
}

const LOCAL_LIVE_TRANSITION_GRACE_SECS: i64 = 15;

pub(crate) fn should_ignore_stale_remote_live_status(
    transition_uid: Option<&str>,
    transition_is_live: Option<bool>,
    transition_at: i64,
    current_uid: &str,
    remote_is_live: bool,
    now: i64,
) -> bool {
    if transition_uid != Some(current_uid) {
        return false;
    }
    let Some(expected_is_live) = transition_is_live else {
        return false;
    };
    if remote_is_live == expected_is_live {
        return false;
    }
    transition_at > 0 && now.saturating_sub(transition_at) < LOCAL_LIVE_TRANSITION_GRACE_SECS
}

pub async fn sync_live_status_runtime(state: &AppState) -> SessionState {
    let (uid, room_id, cookie) = {
        let mut runtime = state.runtime.lock().await;
        let Some(uid) = runtime.config.current_uid.clone() else {
            mark_session_sync_state(&mut runtime.session, true, Some("NO_ACTIVE_USER"));
            return runtime.session.clone();
        };
        let Some(user) = runtime.config.users.get(&uid) else {
            mark_session_sync_state(&mut runtime.session, true, Some("ACTIVE_USER_MISSING"));
            return runtime.session.clone();
        };
        let room_id = if user.room_id.trim().is_empty() {
            runtime.session.room_id.clone()
        } else {
            user.room_id.clone()
        };
        (uid, room_id, user.cookie.clone())
    };

    if room_id.trim().is_empty() {
        let mut runtime = state.runtime.lock().await;
        mark_session_sync_state(&mut runtime.session, true, Some("ROOM_ID_MISSING"));
        return runtime.session.clone();
    }

    let room_info = match fetch_room_info_by_room_id(state, &room_id, Some(&cookie)).await {
        Ok(data) => data,
        Err(_) => {
            let mut runtime = state.runtime.lock().await;
            mark_session_sync_state(&mut runtime.session, true, Some("FETCH_ROOM_INFO_FAILED"));
            return runtime.session.clone();
        }
    };

    let mut pending_remote_stop_seed: Option<(String, String, StopLiveSummaryRecord)> = None;
    let session_snapshot = {
        let mut runtime = state.runtime.lock().await;
        let mut need_save = false;
        if runtime.config.current_uid.as_deref() == Some(&uid) {
            let remote_live_status = room_info["live_status"].as_i64().unwrap_or(0);
            let remote_is_live = openblive_core::live_status::is_live_or_round_status(remote_live_status);
            let now = jiff::Timestamp::now().as_second();
            if should_ignore_stale_remote_live_status(
                runtime.local_live_transition_uid.as_deref(),
                runtime.local_live_transition_is_live,
                runtime.local_live_transition_at,
                &uid,
                remote_is_live,
                now,
            ) {
                log::info!(
                    "[live][sync] ignoring stale remote live_status={} within grace window (expected is_live={:?})",
                    remote_live_status,
                    runtime.local_live_transition_is_live
                );
                return runtime.session.clone();
            }
            if runtime.local_live_transition_uid.as_deref() == Some(&uid) {
                runtime.local_live_transition_uid = None;
                runtime.local_live_transition_is_live = None;
                runtime.local_live_transition_at = 0;
            }
            let was_live = runtime.session.is_live;
            let prev_live_key = runtime.session.live_key.clone();
            let prev_live_time = runtime.session.live_time.clone();
            apply_room_status_to_session(&mut runtime.session, &room_info);
            mark_session_sync_state(&mut runtime.session, false, None);
            if runtime.session.is_live {
                if let Some(uid_key) = runtime.config.current_uid.clone() {
                    if let Some(user) = runtime.config.users.get(&uid_key) {
                        if runtime.session.stream_info.is_none() {
                            runtime.session.stream_info = user.stream_info.clone();
                        }
                    }
                }
            } else {
                runtime.session.stream_info = None;
                if let Some(uid_key) = runtime.config.current_uid.clone() {
                    if let Some(user) = runtime.config.users.get_mut(&uid_key) {
                        let fallback_key = prev_live_key
                            .or_else(|| user.live_key.clone())
                            .unwrap_or_default();
                        if was_live
                            && super::flow::should_replace_stop_summary(
                                user.last_stop_live_summary.as_ref(),
                                &fallback_key,
                                "remote_stop",
                            )
                        {
                            let summary = StopLiveSummaryRecord {
                                live_key: fallback_key,
                                title: user.last_title.clone(),
                                start_time: super::flow::parse_live_time_ts(&prev_live_time),
                                end_time: jiff::Timestamp::now().as_second(),
                                end_reason: "remote_stop".to_string(),
                                cut_off_reason: None,
                                stats: None,
                            };
                            user.last_stop_live_summary = Some(summary.clone());
                            pending_remote_stop_seed =
                                Some((uid_key.clone(), user.cookie.clone(), summary));
                            need_save = true;
                        }
                        if user.live_key.is_some()
                            || user.sub_session_key.is_some()
                            || user.stream_info.is_some()
                        {
                            user.live_key = None;
                            user.sub_session_key = None;
                            user.stream_info = None;
                            need_save = true;
                        }
                    }
                }
            }
        }
        if let Some(room_id_long) = room_info["room_id"].as_i64() {
            let room_id_text = room_id_long.to_string();
            if runtime.config.current_uid.as_deref() == Some(&uid)
                && runtime.session.room_id != room_id_text
            {
                runtime.session.room_id = room_id_text.clone();
                need_save = true;
            }
            if let Some(user) = runtime.config.users.get_mut(&uid) {
                if user.room_id != room_id_text {
                    user.room_id = room_id_text;
                    need_save = true;
                }
            }
        }
        if need_save {
            save_config(&state.config_path, &runtime.config, &state.master_key);
        }

        runtime.session.clone()
    };

    if let Some((ended_uid, ended_cookie, summary)) = pending_remote_stop_seed {
        let state_clone = state.clone();
        tokio::spawn(async move {
            super::flow::finalize_stop_summary_with_seed(
                None,
                state_clone,
                ended_uid,
                ended_cookie,
                summary,
            )
            .await;
        });
    }

    session_snapshot
}

pub async fn sync_live_status(state: &AppState) -> CmdResult {
    let session = sync_live_status_runtime(&state).await;
    Ok(wrap_ok(serde_json::to_value(session).unwrap()))
}

pub async fn sync_live_room_profile_runtime(state: &AppState, accept_remote: bool) -> CmdResult {
    let (uid, user) = {
        let runtime = state.runtime.lock().await;
        let uid = runtime
            .config
            .current_uid
            .clone()
            .ok_or_else(|| "i18n.common.not_logged_in".to_string())?;
        let user = runtime
            .config
            .users
            .get(&uid)
            .cloned()
            .ok_or_else(|| "i18n.common.not_logged_in".to_string())?;
        (uid, user)
    };

    if user.room_id.is_empty() {
        let cover = normalize_cover_url(&user.last_cover);
        let cover_asset_url = if !user.last_cover_asset.trim().is_empty() {
            user.last_cover_asset.clone()
        } else {
            load_cached_cover_data_url(&state.config_path, &cover).unwrap_or_default()
        };
        let parent = user
            .last_area_name
            .first()
            .cloned()
            .unwrap_or_else(String::new);
        let child = user
            .last_area_name
            .get(1)
            .cloned()
            .unwrap_or_else(String::new);
        return Ok(wrap_ok(json!({
            "title": user.last_title,
            "room_news": user.last_room_news,
            "parent": parent,
            "child": child,
            "area_id": user.last_area_id.parse::<u64>().ok(),
            "tags": user.last_tags,
            "cover": cover,
            "cover_asset_url": cover_asset_url,
            "profile_state": user.live_profile_state,
            "from_cache": true
        })));
    }

    let result = fetch_room_info_by_room_id(&state, &user.room_id, Some(&user.cookie)).await;

    match result {
        Ok(data) => {
            let title = data["title"]
                .as_str()
                .unwrap_or(&user.last_title)
                .to_string();
            let parent = data["parent_area_name"].as_str().unwrap_or("").to_string();
            let child = data["area_name"].as_str().unwrap_or("").to_string();
            let area_id = data["area_id"]
                .as_u64()
                .or_else(|| user.last_area_id.parse::<u64>().ok());
            let tags = split_tags(data["tags"].as_str().unwrap_or(""));
            let room_id = data["room_id"]
                .as_i64()
                .map(|value| value.to_string())
                .unwrap_or_else(|| user.room_id.clone());
            let pre_live = fetch_pre_live_info(&state, &user.cookie).await.ok();
            let remote_cover = pre_live
                .as_ref()
                .and_then(|value| value["cover"]["url"].as_str())
                .unwrap_or(&user.last_cover)
                .to_string();
            let room_news_remote = fetch_room_news(&state, &room_id, &uid, &user.cookie)
                .await
                .ok();
            let room_news = room_news_remote
                .as_ref()
                .and_then(|value| value["content"].as_str())
                .unwrap_or(&user.last_room_news)
                .to_string();
            let remote_cover_asset =
                ensure_cover_data_url(&state.client, &state.config_path, &remote_cover)
                    .await
                    .unwrap_or_default();
            let remote_recent_areas =
                fetch_remote_recent_areas(&state, &room_id, &user.cookie).await;
            let cover_review = cover_review_from_audit_status(
                pre_live
                    .as_ref()
                    .and_then(|value| value["cover"]["auditStatus"].as_i64()),
                !remote_cover.trim().is_empty(),
            )
            .to_string();
            let cover_message = pre_live
                .as_ref()
                .and_then(|value| value["cover"]["auditReason"].as_str())
                .unwrap_or("")
                .to_string();

            let mut runtime = state.runtime.lock().await;
            if let Some(current) = runtime.config.users.get_mut(&uid) {
                apply_profile_state_from_remote(
                    current,
                    &title,
                    &parent,
                    &child,
                    area_id,
                    &tags,
                    &remote_cover,
                    &cover_review,
                    &cover_message,
                    accept_remote,
                );
                if !room_id.is_empty() {
                    current.room_id = room_id.clone();
                }
                current.last_cover_asset = remote_cover_asset.clone();
                current.last_room_news = room_news.clone();
                if !remote_recent_areas.is_empty() {
                    merge_remote_recent_areas(current, &remote_recent_areas);
                }
            }
            if runtime.config.current_uid.as_deref() == Some(&uid) {
                runtime.session.current_area_id = area_id;
                runtime.session.current_area_names = if parent.is_empty() || child.is_empty() {
                    runtime.session.current_area_names.clone()
                } else {
                    vec![parent.clone(), child.clone()]
                };
                runtime.session.current_tags = tags.clone();
                let remote_live_status = data["live_status"].as_i64().unwrap_or(0);
                let remote_is_live =
                    openblive_core::live_status::is_live_or_round_status(remote_live_status);
                let now = jiff::Timestamp::now().as_second();
                if should_ignore_stale_remote_live_status(
                    runtime.local_live_transition_uid.as_deref(),
                    runtime.local_live_transition_is_live,
                    runtime.local_live_transition_at,
                    &uid,
                    remote_is_live,
                    now,
                ) {
                    log::info!(
                        "[live][profile] ignoring stale remote live_status={} within grace window (expected is_live={:?})",
                        remote_live_status,
                        runtime.local_live_transition_is_live
                    );
                } else {
                    if runtime.local_live_transition_uid.as_deref() == Some(&uid) {
                        runtime.local_live_transition_uid = None;
                        runtime.local_live_transition_is_live = None;
                        runtime.local_live_transition_at = 0;
                    }
                    apply_room_status_to_session(&mut runtime.session, &data);
                    if !runtime.session.is_live {
                        if let Some(current) = runtime.config.users.get_mut(&uid) {
                            current.live_key = None;
                            current.sub_session_key = None;
                        }
                    }
                }
                apply_room_area_to_session(&mut runtime.session, &data);
                if !room_id.is_empty() {
                    runtime.session.room_id = room_id;
                }
            }
            save_config(&state.config_path, &runtime.config, &state.master_key);

            Ok(wrap_ok(json!({
                "title": title,
                "room_news": room_news,
                "parent": parent,
                "child": child,
                "area_id": area_id,
                "tags": tags,
                "cover": normalize_cover_url(&remote_cover),
                "cover_asset_url": remote_cover_asset,
                "profile_state": runtime
                    .config
                    .users
                    .get(&uid)
                    .map(|user| user.live_profile_state.clone()),
                "from_cache": false
            })))
        }
        Err(_) => {
            let parent = user
                .last_area_name
                .first()
                .cloned()
                .unwrap_or_else(String::new);
            let child = user
                .last_area_name
                .get(1)
                .cloned()
                .unwrap_or_else(String::new);

            let mut runtime = state.runtime.lock().await;
            if runtime.config.current_uid.as_deref() == Some(&uid) {
                runtime.session.current_area_id = user.last_area_id.parse::<u64>().ok();
                runtime.session.current_area_names = user.last_area_name.clone();
                runtime.session.current_tags = user.last_tags.clone();
            }

            Ok(wrap_ok(json!({
                "title": user.last_title,
                "room_news": user.last_room_news,
                "parent": parent,
                "child": child,
                "area_id": user.last_area_id.parse::<u64>().ok(),
                "tags": user.last_tags,
                "cover": normalize_cover_url(&user.last_cover),
                "cover_asset_url": if !user.last_cover_asset.trim().is_empty() {
                    user.last_cover_asset.clone()
                } else {
                    load_cached_cover_data_url(&state.config_path, &user.last_cover).unwrap_or_default()
                },
                "profile_state": user.live_profile_state,
                "from_cache": true
            })))
        }
    }
}

pub async fn sync_live_room_profile(
    accept_remote: Option<bool>,
    state: &AppState,
) -> CmdResult {
    sync_live_room_profile_runtime(&state, accept_remote.unwrap_or(false)).await
}

#[cfg(test)]
mod tests {
    use super::should_ignore_stale_remote_live_status;

    #[test]
    fn grace_window_ignores_stale_remote_status_until_caught_up_or_expired() {
        // Just started live locally at t=1000; remote still reports offline at t=1005 -> ignore
        assert!(should_ignore_stale_remote_live_status(
            Some("1001"),
            Some(true),
            1000,
            "1001",
            false,
            1005
        ));
        // Remote caught up and reports live -> do not ignore
        assert!(!should_ignore_stale_remote_live_status(
            Some("1001"),
            Some(true),
            1000,
            "1001",
            true,
            1005
        ));
        // Grace window expired at t=1015 -> do not ignore (remote stop takes effect)
        assert!(!should_ignore_stale_remote_live_status(
            Some("1001"),
            Some(true),
            1000,
            "1001",
            false,
            1015
        ));
        // Different uid -> do not ignore
        assert!(!should_ignore_stale_remote_live_status(
            Some("1001"),
            Some(true),
            1000,
            "2002",
            false,
            1005
        ));
        // Just stopped live locally at t=2000; remote still reports live at t=2004 -> ignore
        assert!(should_ignore_stale_remote_live_status(
            Some("1001"),
            Some(false),
            2000,
            "1001",
            true,
            2004
        ));
    }
}

