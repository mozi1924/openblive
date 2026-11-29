use super::client_version::{refresh_live_client_version_inner, resolve_live_client_version};
use super::common::{
    clear_user_auth_flags, error_message, is_auth_invalid_code, live_platform,
    mark_current_user_login_invalid,
};
use super::dashboard::fetch_stop_live_stats_value;
use super::danmu::start_danmu_monitor_inner;
use super::linkage::{
    apply_command_template, build_command_template_context, build_primary_push_fallback_context,
    empty_command_template_context, normalize_live_control_mode, obs_ws_start_stream,
    obs_ws_stop_stream, resolve_obs_stream_settings, rewrite_stream_server_host,
    spawn_shell_command, spawn_shell_command_checked,
};
use super::profile::push_recent_area;
use super::profile_sync::sync_live_status_runtime;
use super::session::{
    apply_live_session_identity, clear_live_session_identity, resolve_current_auth_context,
};
use super::stream::{
    collect_stream_endpoints, is_srt_protocol, select_primary_endpoint_for_mode,
    summarize_endpoints_masked,
};
use crate::state::AppState;
use crate::state_event::{emit_runtime_snapshot, emit_studio_state_event};
use openblive_bili::bili::livehime_sign;
use openblive_bili::client::RequestProfile;
use openblive_core::config::save_config;
use openblive_core::constants::CmdResult;
use openblive_core::endpoints;
use openblive_core::host::RuntimeHost;
use openblive_core::live_status::{
    is_live_or_round_status, resolve_live_status, LIVE_STATUS_LIVE, LIVE_STATUS_OFFLINE,
};
use openblive_core::models::StopLiveSummaryRecord;
use openblive_core::response::wrap_ok;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

async fn resolve_start_live_ts(state: &AppState, cookie: &str) -> String {
    let local_ts = jiff::Timestamp::now().as_second().to_string();
    let value = match state
        .client
        .get_json_with_cookie(&endpoints::api("/x/report/click/now"), &[], cookie)
        .await
    {
        Ok(value) => value,
        Err(_) => return local_ts,
    };

    value["data"]["now"]
        .as_i64()
        .filter(|ts| *ts > 0)
        .map(|ts| ts.to_string())
        .unwrap_or(local_ts)
}

fn select_srt_speed_test_ip(response: &serde_json::Value) -> Option<String> {
    response["data"]["nodes"].as_array().and_then(|nodes| {
        nodes.iter().find_map(|node| {
            let protocol = node["protocol"].as_str().unwrap_or("").trim();
            let ip = node["ip"].as_str().unwrap_or("").trim();
            let addr = node["addr"].as_str().unwrap_or("").trim();
            let addr_lower = addr.to_ascii_lowercase();
            let valid_addr = addr.is_empty()
                || addr_lower.starts_with("srt://")
                || addr_lower.starts_with("rtmpsrt://");
            if is_srt_protocol(protocol) && !ip.is_empty() && valid_addr {
                Some(ip.to_string())
            } else {
                None
            }
        })
    })
}

async fn fetch_srt_recommendation_ip(
    state: &AppState,
    cookie: &str,
    room_id: &str,
    area: u64,
    build: u64,
) -> Option<String> {
    let params = [
        ("room_id", room_id.to_string()),
        ("platform", live_platform()),
        ("build", build.to_string()),
        ("area_v2_id", area.to_string()),
        ("free_tab", "0".to_string()),
    ];
    let response = match state
        .client
        .get_json_with_profile(
            &endpoints::live_api("/xlive/app-blink/v1/upStreamConfig/GetUpStreamSpeedTestInfo"),
            &params,
            cookie,
            RequestProfile::App,
        )
        .await
    {
        Ok(value) => value,
        Err(error) => {
            log::warn!("[live][srt] speed test request failed: {error}");
            return None;
        }
    };

    if response["code"].as_i64().unwrap_or(-1) != 0 {
        log::warn!(
            "[live][srt] speed test api error: code={}, msg={}",
            response["code"].as_i64().unwrap_or(-1),
            error_message(&response, "")
        );
        return None;
    }

    let node_count = response["data"]["nodes"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);
    let selected = select_srt_speed_test_ip(&response);
    log::info!(
        "[live][srt] speed test nodes={}, matched_srt_ip={}",
        node_count,
        selected.is_some()
    );
    selected
}

async fn build_signed_stop_live_form(
    state: &AppState,
    room_id: &str,
    csrf: &str,
) -> BTreeMap<String, String> {
    let (version, build, _) = resolve_live_client_version(state, false).await;
    let ts = jiff::Timestamp::now().as_second().to_string();
    let mut base = BTreeMap::new();
    base.insert("room_id".into(), room_id.to_string());
    let mut form = livehime_sign(&base, true, &version, build, &live_platform(), &ts);
    form.insert("csrf".into(), csrf.to_string());
    form.insert("csrf_token".into(), csrf.to_string());
    form
}

fn spawn_report_face_recognition(
    state: &AppState,
    cookie: String,
    csrf: String,
    room_id: String,
    area: u64,
    auth_code: i64,
    message: String,
) {
    let state = state.clone();
    tokio::spawn(async move {
        let (version, build, _) = resolve_live_client_version(&state, false).await;
        let ts = jiff::Timestamp::now().as_second().to_string();
        let mut params = BTreeMap::new();
        params.insert("area_v2_id".into(), area.to_string());
        params.insert("csrf".into(), csrf.clone());
        params.insert("csrf_token".into(), csrf);
        params.insert("face_auth_code".into(), auth_code.to_string());
        params.insert("face_auth_message".into(), message);
        params.insert("room_id".into(), room_id);
        params.insert("scene".into(), "startLive".to_string());
        let signed = livehime_sign(&params, true, &version, build, &live_platform(), &ts);
        if let Err(error) = state
            .client
            .post_form_with_profile(
                &endpoints::live_api("/xlive/app-blink/v1/preLive/ReportFaceRecognition"),
                &signed,
                &cookie,
                RequestProfile::App,
            )
            .await
        {
            log::warn!("[live][face_auth] ReportFaceRecognition failed: {error}");
        }
    });
}

fn spawn_face_auth_v1_poller(
    host: Arc<dyn RuntimeHost>,
    state: &AppState,
    cookie: String,
    csrf: String,
    room_id: String,
) {
    let client = state.client.clone();
    tokio::spawn(async move {
        let url = endpoints::live_api("/xlive/app-blink/v1/preLive/IsUserIdentifiedByFaceAuth");
        let start_time = std::time::Instant::now();
        let mut verified = false;

        while start_time.elapsed().as_secs() < 120 {
            let mut params = BTreeMap::new();
            params.insert("room_id".to_string(), room_id.clone());
            params.insert("face_auth_code".to_string(), "60024".to_string());
            params.insert("csrf".to_string(), csrf.clone());
            params.insert("csrf_token".to_string(), csrf.clone());
            params.insert("visit_id".to_string(), String::new());

            match client
                .post_form_with_profile(&url, &params, &cookie, RequestProfile::App)
                .await
            {
                Ok(resp) => {
                    if resp["data"]["is_identified"].as_bool().unwrap_or(false) {
                        verified = true;
                        break;
                    }
                }
                Err(error) => {
                    log::warn!("[live][face_auth] IsUserIdentifiedByFaceAuth poll failed: {error}");
                }
            }
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        }

        if verified {
            log::info!("[live][face_auth] V1 face verification succeeded");
            emit_studio_state_event(
                host.as_ref(),
                "live.face_auth_success",
                "is_user_identified_by_face_auth",
                json!({ "ok": true, "auth_type": 60024 }),
            );
        } else {
            log::info!("[live][face_auth] V1 face verification timed out");
            emit_studio_state_event(
                host.as_ref(),
                "live.face_auth_failed",
                "is_user_identified_by_face_auth",
                json!({ "ok": false, "auth_type": 60024, "reason": "timeout" }),
            );
        }
    });
}

fn spawn_report_live_data(
    state: &AppState,
    cookie: String,
    csrf: String,
    uid: String,
    title: String,
    cover_url: String,
) {
    let state = state.clone();
    tokio::spawn(async move {
        let (version, build, _) = resolve_live_client_version(&state, false).await;
        let ts = jiff::Timestamp::now().as_second().to_string();
        let platform = live_platform();
        let mut query_base = BTreeMap::new();
        query_base.insert("csrf".into(), csrf.clone());
        query_base.insert("csrf_token".into(), csrf);
        let signed_query = livehime_sign(&query_base, true, &version, build, &platform, &ts);
        let Ok(query_str) = serde_urlencoded::to_string(&signed_query) else {
            return;
        };
        let url = format!(
            "{}?{query_str}",
            endpoints::live_api("/xlive/app-blink/v1/report/ReportData")
        );

        let mut report_data = BTreeMap::new();
        report_data.insert("broad_type".into(), "0".into());
        report_data.insert("cover".into(), cover_url);
        report_data.insert(
            "ctime".into(),
            jiff::ZonedDateTime::now().strftime("%Y/%m/%d %H:%M:%S").to_string(),
        );
        report_data.insert(
            "definition".into(),
            r#"{"code_rate":"3000","frame_rate":"60","resolution_ratio":"1920x1080"}"#.into(),
        );
        report_data.insert("is_obs".into(), "0".into());
        report_data.insert("is_simple".into(), "1".into());
        report_data.insert("platform".into(), platform);
        report_data.insert("ruid".into(), uid);
        report_data.insert("screen_status".into(), "1".into());
        report_data.insert("title".into(), title);
        report_data.insert("type_status".into(), "1".into());
        report_data.insert("version".into(), version);

        if let Err(error) = state
            .client
            .post_form_with_profile(&url, &report_data, &cookie, RequestProfile::App)
            .await
        {
            log::warn!("[live][report] ReportData failed: {error}");
        }
    });
}

async fn request_start_live(
    state: &AppState,
    cookie: &str,
    room_id: &str,
    csrf: &str,
    area: u64,
    prefer_protocol: &str,
    force_refresh_identity: bool,
) -> Result<(serde_json::Value, String, u64), String> {
    let (version, build, _) = resolve_live_client_version(state, force_refresh_identity).await;
    let platform = live_platform();
    let wants_srt = matches!(
        prefer_protocol.trim().to_ascii_lowercase().as_str(),
        "srt_fallback_rtmp" | "srt_only"
    );
    let (ts, srt_ip) = tokio::join!(resolve_start_live_ts(state, cookie), async {
        if wants_srt {
            fetch_srt_recommendation_ip(state, cookie, room_id, area, build).await
        } else {
            None
        }
    });

    let mut form = BTreeMap::new();
    form.insert("room_id".into(), room_id.to_string());
    form.insert("area_v2".into(), area.to_string());
    form.insert("backup_stream".into(), "0".into());
    form.insert("type".into(), "2".into());
    form.insert("csrf_token".into(), csrf.to_string());
    form.insert("csrf".into(), csrf.to_string());

    if let Some(ip) = srt_ip {
        form.insert("recommend_protocol".into(), "srt".to_string());
        form.insert("recommend_ip".into(), ip);
    }

    let signed = livehime_sign(&form, true, &version, build, &platform, &ts);
    let response = state
        .client
        .post_form_with_profile(
            &endpoints::live_api("/room/v1/Room/startLive"),
            &signed,
            cookie,
            RequestProfile::App,
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok((response, version, build))
}

fn override_stream_addr(original_addr: &str, custom: &str) -> String {
    let custom = custom.trim();
    if custom.is_empty() {
        return original_addr.to_string();
    }
    if custom.contains("://") {
        custom.to_string()
    } else {
        rewrite_stream_server_host(original_addr, custom).unwrap_or_else(|| original_addr.to_string())
    }
}

pub(crate) async fn start_live_inner(host: &Arc<dyn RuntimeHost>, state: &AppState) -> CmdResult {
    let (uid_str, room_id, csrf, mut cookie, area, prefer_protocol, report_title, report_cover) = {
        let runtime = state.runtime.lock().await;
        let (uid, room_id, csrf, cookie) = resolve_current_auth_context(&runtime)?;
        let area = runtime.session.current_area_id.unwrap_or(235);
        let prefer_protocol = runtime.config.prefer_stream_protocol.clone();
        let (report_title, report_cover) = runtime
            .config
            .users
            .get(&uid)
            .map(|user| (user.last_title.clone(), user.last_cover.clone()))
            .unwrap_or_default();
        (
            uid,
            room_id,
            csrf,
            cookie,
            area,
            prefer_protocol,
            report_title,
            report_cover,
        )
    };
    if room_id.is_empty() {
        return Err("i18n.live.error.room_id_missing".into());
    }
    if csrf.is_empty() {
        return Err("i18n.live.error.csrf_missing".into());
    }
    if cookie.trim().is_empty() {
        return Err("i18n.account.error.local_credential_empty".into());
    }

    crate::auth::enrich_current_device_identity(state, &mut cookie).await;

    let room_id_for_rollback = room_id.clone();
    let csrf_for_rollback = csrf.clone();
    let (mut response, used_version, used_build) =
        request_start_live(state, &cookie, &room_id, &csrf, area, &prefer_protocol, false).await?;
    let mut code = response["code"].as_i64().unwrap_or(-1);
    if matches!(code, 60024 | 60043) {
        if let Ok((new_version, new_build)) = refresh_live_client_version_inner(state).await {
            if new_version != used_version || new_build != used_build {
                let (response_retry, _, _) = request_start_live(
                    state,
                    &cookie,
                    &room_id,
                    &csrf,
                    area,
                    &prefer_protocol,
                    false,
                )
                .await?;
                response = response_retry;
                code = response["code"].as_i64().unwrap_or(-1);
            }
        }
    }
    if code == 60024 {
        let qr = response["data"]["qr"].as_str().unwrap_or("").to_string();
        let msg = error_message(&response, "face_auth_60024");
        spawn_report_face_recognition(
            state,
            cookie.clone(),
            csrf.clone(),
            room_id.clone(),
            area,
            60024,
            msg,
        );
        spawn_face_auth_v1_poller(Arc::clone(host), state, cookie, csrf, room_id);
        return Ok(json!({ "code": 60024, "msg": "i18n.live.face_auth_required", "qr": qr }));
    }
    if code == 60043 {
        let msg = error_message(&response, "face_auth_60043");
        spawn_report_face_recognition(
            state,
            cookie.clone(),
            csrf.clone(),
            room_id.clone(),
            area,
            60043,
            msg,
        );
        let v_voucher = response["data"]["risk_extra"]["v_voucher"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let mut reg_form = BTreeMap::new();
        reg_form.insert("v_voucher".into(), v_voucher.clone());
        reg_form.insert("dm_track".into(), "[]".into());
        reg_form.insert("csrf".into(), csrf.clone());

        let reg_response = state
            .client
            .post_form_with_profile(
                &endpoints::api("/x/gaia-vgate/v2/register"),
                &reg_form,
                &cookie,
                RequestProfile::Web,
            )
            .await
            .map_err(|e| format!("v2 register request failed: {}", e))?;

        let content_enc = reg_response["data"]["content"]
            .as_str()
            .ok_or_else(|| "v2 register response missing content".to_string())?;

        let decrypted_data = openblive_bili::captcha::decrypt_captcha(&v_voucher, content_enc)?;

        let token = decrypted_data["token"]
            .as_str()
            .ok_or_else(|| "decrypted content missing token".to_string())?
            .to_string();

        let risk_type = decrypted_data["type"]
            .as_str()
            .ok_or_else(|| "decrypted content missing type".to_string())?;

        if risk_type != "realname" {
            return Err(format!("Unsupported risk type: {}", risk_type));
        }

        let obfuscated_token = openblive_bili::captcha::obfuscate_token(&token, None, None);

        let t_inner = urlencoding::encode(&obfuscated_token);
        let t_encoded = urlencoding::encode(&t_inner);
        let qr_url = format!("https://www.bilibili.com/h5/risk-control/realname?t={}", t_encoded);

        // Spawn validatePreCheck background polling task
        let client_clone = state.client.clone();
        let cookie_clone = cookie.clone();
        let csrf_clone = csrf.clone();
        let token_clone = token.clone();
        let host_handle = Arc::clone(host);

        tokio::spawn(async move {
            let url = endpoints::api("/x/gaia-vgate/v2/validatePreCheck");
            let start_time = std::time::Instant::now();
            let mut outcome_status: i64 = 0;

            while start_time.elapsed().as_secs() < 120 {
                let mut params = BTreeMap::new();
                params.insert("token".to_string(), token_clone.clone());
                params.insert("dm_track".to_string(), openblive_bili::captcha::gen_dm_track());
                params.insert("csrf".to_string(), csrf_clone.clone());

                match client_clone
                    .post_form_with_profile(&url, &params, &cookie_clone, RequestProfile::Web)
                    .await
                {
                    Ok(resp) => {
                        if let Some(status) = resp["data"]["status"].as_i64() {
                            if status == 1 {
                                outcome_status = 1;
                                break;
                            }
                            if status >= 2 {
                                outcome_status = status;
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("validatePreCheck poll failed: {}", e);
                    }
                }
                tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
            }

            if outcome_status == 1 {
                log::info!("Face verification succeeded!");
                emit_studio_state_event(
                    host_handle.as_ref(),
                    "live.face_auth_success",
                    "validate_pre_check",
                    json!({ "ok": true, "auth_type": 60043 }),
                );
            } else {
                log::info!("Face verification timed out or failed: status={outcome_status}");
                emit_studio_state_event(
                    host_handle.as_ref(),
                    "live.face_auth_failed",
                    "validate_pre_check",
                    json!({
                        "ok": false,
                        "auth_type": 60043,
                        "status": outcome_status,
                        "reason": if outcome_status >= 2 { "failed_or_expired" } else { "timeout" }
                    }),
                );
            }
        });

        return Ok(json!({ "code": 60043, "msg": "i18n.live.face_auth_required", "qr": qr_url }));
    }
    if code != 0 {
        if is_auth_invalid_code(code) {
            mark_current_user_login_invalid(
                state,
                &format!(
                    "start_live code={code}, msg={}",
                    error_message(&response, "")
                ),
            )
            .await;
            return Err("i18n.common.login_expired_relogin".into());
        }
        return Err(error_message(
            &response,
            "i18n.live.error.start_live_failed",
        ));
    }

    let stream_data = &response["data"];
    let (
        force_custom_push_url,
        custom_push_url,
        live_control_mode,
        obs_ws_url,
        obs_ws_password,
        start_command_template,
    ) = {
        let runtime = state.runtime.lock().await;
        (
            runtime.config.force_custom_push_url,
            runtime.config.custom_push_url.clone(),
            normalize_live_control_mode(&runtime.config.live_control_mode).to_string(),
            runtime.config.obs_ws_url.clone(),
            runtime.config.obs_ws_password.clone(),
            runtime.config.on_live_start_command.clone(),
        )
    };

    let mut endpoints = collect_stream_endpoints(stream_data);
    if force_custom_push_url && !custom_push_url.trim().is_empty() {
        for ep in &mut endpoints {
            if ep.protocol == "rtmp" {
                ep.addr = override_stream_addr(&ep.addr, &custom_push_url);
                ep.full_url = format!("{}{}", ep.addr, ep.code);
            }
        }
    }
    let (primary, srt_fallback_used) =
        select_primary_endpoint_for_mode(&endpoints, &prefer_protocol, &live_control_mode);
    log::info!(
        "[live][stream] mode={}, prefer={}, primary={}, srt_fallback_used={}, endpoints=[{}]",
        live_control_mode,
        prefer_protocol,
        primary.as_ref().map(|item| item.protocol.as_str()).unwrap_or("none"),
        srt_fallback_used,
        summarize_endpoints_masked(&endpoints),
    );
    if prefer_protocol.trim().eq_ignore_ascii_case("srt_only") && primary.is_none() {
        let rollback_form =
            build_signed_stop_live_form(state, &room_id_for_rollback, &csrf_for_rollback).await;
        let _ = state
            .client
            .post_form_with_profile(
                &endpoints::live_api("/room/v1/Room/stopLive"),
                &rollback_form,
                &cookie,
                RequestProfile::App,
            )
            .await;
        return Err("i18n.live.error.srt_unavailable".into());
    }
    let primary_context = primary
        .as_ref()
        .map(build_command_template_context)
        .unwrap_or_else(empty_command_template_context);

    let linkage_result = match live_control_mode.as_str() {
        "obs_ws" => match resolve_obs_stream_settings(&primary_context) {
            Err(err) => Err(err),
            Ok(_) => {
                let obs_ws_url_bg = obs_ws_url.clone();
                let obs_ws_password_bg = obs_ws_password.clone();
                let primary_context_bg = primary_context.clone();
                tokio::spawn(async move {
                    if let Err(error) = obs_ws_start_stream(
                        &obs_ws_url_bg,
                        &obs_ws_password_bg,
                        &primary_context_bg,
                    )
                    .await
                    {
                        log::warn!("[live][obs] async start linkage failed: {error}");
                    }
                });
                Ok(())
            }
        },
        "command" => {
            if start_command_template.trim().is_empty() {
                Err("i18n.live.error.command_start_template_missing".to_string())
            } else {
                let command = apply_command_template(&start_command_template, &primary_context)?;
                match spawn_shell_command_checked(&command).await {
                    Ok(()) => Ok(()),
                    Err(first_error) => {
                        if let Some(fallback_context) = build_primary_push_fallback_context(
                            &primary_context,
                            Some(custom_push_url.as_str()),
                        ) {
                            let fallback_command =
                                apply_command_template(&start_command_template, &fallback_context)?;
                            match spawn_shell_command_checked(&fallback_command).await {
                                Ok(()) => {
                                    log::info!(
                                        "[live][command] process exit non-zero detected, fallback to {} succeeded",
                                        fallback_context.server
                                    );
                                    Ok(())
                                }
                                Err(fallback_error) => Err(format!(
                                    "i18n.live.error.command_fallback_failed:first={first_error}, fallback={fallback_error}"
                                )),
                            }
                        } else {
                            Err(first_error)
                        }
                    }
                }
            }
        }
        _ => Ok(()),
    };

    if let Err(link_error) = linkage_result {
        let rollback_form =
            build_signed_stop_live_form(state, &room_id_for_rollback, &csrf_for_rollback).await;
        let _ = state
            .client
            .post_form_with_profile(
                &endpoints::live_api("/room/v1/Room/stopLive"),
                &rollback_form,
                &cookie,
                RequestProfile::App,
            )
            .await;
        return Err(format!(
            "i18n.live.error.start_linkage_failed_with_rollback:{link_error}"
        ));
    }

    spawn_report_live_data(
        state,
        cookie.clone(),
        csrf.clone(),
        uid_str,
        report_title,
        report_cover,
    );

    let live_key = stream_data["live_key"].as_str();
    let sub_session_key = stream_data["sub_session_key"].as_str();

    let mut runtime = state.runtime.lock().await;
    let now_ts = jiff::Timestamp::now().as_second();
    runtime.session.is_live = true;
    runtime.session.live_status = Some(LIVE_STATUS_LIVE);
    runtime.local_live_transition_uid = runtime.config.current_uid.clone();
    runtime.local_live_transition_is_live = Some(true);
    runtime.local_live_transition_at = now_ts;
    if runtime.session.live_time.trim().is_empty() {
        runtime.session.live_time = now_ts.to_string();
    }
    apply_live_session_identity(&mut runtime.session, live_key, sub_session_key);
    let session_live_key = runtime.session.live_key.clone();
    let session_sub_session_key = runtime.session.sub_session_key.clone();
    let current_area = if runtime.session.current_area_names.len() >= 2 {
        Some((
            runtime.session.current_area_names[0].clone(),
            runtime.session.current_area_names[1].clone(),
        ))
    } else {
        None
    };
    if let Some(uid) = runtime.config.current_uid.clone() {
        if let Some(user) = runtime.config.users.get_mut(&uid) {
            clear_user_auth_flags(user);
            user.live_key = session_live_key;
            user.sub_session_key = session_sub_session_key;
            if let Some((parent, child)) = current_area {
                push_recent_area(user, &parent, &child);
            } else if user.last_area_name.len() >= 2 {
                let parent = user.last_area_name[0].clone();
                let child = user.last_area_name[1].clone();
                push_recent_area(user, &parent, &child);
            }
        }
    }
    save_config(&state.config_path, &runtime.config, &state.master_key);

    let (primary_addr, primary_code) = primary
        .as_ref()
        .map(|item| (item.addr.clone(), item.code.clone()))
        .unwrap_or_default();

    Ok(wrap_ok(json!({
        "rtmp1": {
            "addr": primary_addr,
            "code": primary_code
        },
        "primary": primary,
        "protocols": stream_data["protocols"],
        "endpoints": endpoints,
        "primary_protocol": primary.as_ref().map(|item| item.protocol.clone()).unwrap_or_default(),
        "srt_fallback_used": srt_fallback_used,
        "live_key": stream_data["live_key"],
        "sub_session_key": stream_data["sub_session_key"],
        "status": stream_data["status"],
        "need_face_auth": stream_data["need_face_auth"],
        "service_source": stream_data["service_source"],
        "up_stream_extra": stream_data["up_stream_extra"]
    })))
}

async fn preflight_update_pre_live_info(state: &AppState) -> Result<serde_json::Value, String> {
    let (csrf, cookie, title) = {
        let runtime = state.runtime.lock().await;
        let (uid, _room_id, csrf, cookie) = resolve_current_auth_context(&runtime)?;
        let title = runtime
            .config
            .users
            .get(&uid)
            .map(|user| {
                let submitted = user.live_profile_state.title.submitted.trim();
                if !submitted.is_empty() {
                    submitted.to_string()
                } else {
                    user.last_title.trim().to_string()
                }
            })
            .unwrap_or_default();
        (csrf, cookie, title)
    };
    if csrf.is_empty() {
        return Err("i18n.live.error.csrf_missing".into());
    }
    if cookie.trim().is_empty() {
        return Err("i18n.account.error.local_credential_empty".into());
    }
    if title.trim().is_empty() {
        return Ok(json!({
            "ok": true,
            "skipped": true,
            "reason": "TITLE_EMPTY",
        }));
    }

    let mut form = BTreeMap::new();
    form.insert("csrf".into(), csrf.clone());
    form.insert("csrf_token".into(), csrf);
    form.insert("platform".into(), "web".to_string());
    form.insert("mobi_app".into(), "web".to_string());
    form.insert("build".into(), "1".to_string());
    form.insert("title".into(), title.clone());

    let value = state
        .client
        .post_form_with_cookie(
            &endpoints::live_api("/xlive/app-blink/v1/preLive/UpdatePreLiveInfo"),
            &form,
            &cookie,
        )
        .await
        .map_err(|error| error.to_string())?;
    let code = value["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        if is_auth_invalid_code(code) {
            mark_current_user_login_invalid(
                state,
                &format!(
                    "preflight_update_pre_live_info code={code}, msg={}",
                    error_message(&value, "")
                ),
            )
            .await;
            return Err("i18n.common.login_expired_relogin".into());
        }
        return Err(error_message(&value, "i18n.live.error.update_title_failed"));
    }

    let audit_info = value["data"]["audit_info"].clone();
    Ok(json!({
        "ok": true,
        "skipped": false,
        "title": title,
        "audit_title_status": audit_info["audit_title_status"].as_i64().unwrap_or(-1),
        "audit_title_reason": audit_info["audit_title_reason"].as_str().unwrap_or(""),
    }))
}

pub(crate) fn parse_live_time_ts(raw: &str) -> i64 {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    if let Ok(ts) = trimmed.parse::<i64>() {
        if ts > 0 {
            return ts;
        }
    }
    if let Ok(dt) = jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M:%S", trimmed) {
        if let Ok(ts) = jiff::tz::Offset::constant(8).to_timestamp(dt) {
            return ts.as_second();
        }
    }
    0
}

pub(crate) fn should_replace_stop_summary(
    existing: Option<&StopLiveSummaryRecord>,
    new_live_key: &str,
    new_end_reason: &str,
) -> bool {
    let Some(prev) = existing else {
        return true;
    };
    if !new_live_key.is_empty() && !prev.live_key.is_empty() && prev.live_key != new_live_key {
        return true;
    }
    if prev.end_reason == "manual" && new_end_reason != "manual" {
        return false;
    }
    if prev.end_reason == "cut_off" && new_end_reason == "remote_stop" {
        return false;
    }
    if prev.end_reason == "remote_stop" && new_end_reason == "cut_off" {
        return true;
    }
    if prev.end_reason == new_end_reason
        && !new_live_key.is_empty()
        && prev.live_key == new_live_key
        && prev.stats.is_some()
    {
        return false;
    }
    true
}

pub(crate) async fn finalize_stop_summary_with_seed(
    host: Option<Arc<dyn RuntimeHost>>,
    state: AppState,
    uid: String,
    cookie: String,
    mut summary: StopLiveSummaryRecord,
) {
    if summary.stats.is_none() && !summary.live_key.trim().is_empty() && !cookie.trim().is_empty()
    {
        summary.stats = fetch_stop_live_stats_value(&state, &cookie, &summary.live_key).await;
        let mut runtime = state.runtime.lock().await;
        if let Some(user) = runtime.config.users.get_mut(&uid) {
            let should_update = user
                .last_stop_live_summary
                .as_ref()
                .map(|cur| {
                    cur.live_key == summary.live_key && cur.end_reason == summary.end_reason
                })
                .unwrap_or(true);
            if should_update {
                user.last_stop_live_summary = Some(summary.clone());
                save_config(&state.config_path, &runtime.config, &state.master_key);
            }
        }
    }

    if let Some(host_ref) = host {
        let payload = serde_json::to_value(&summary).unwrap_or_else(|_| json!({}));
        if summary.end_reason == "cut_off" {
            emit_studio_state_event(
                host_ref.as_ref(),
                "live.cut_off",
                "live_ended",
                payload.clone(),
            );
        }
        emit_studio_state_event(
            host_ref.as_ref(),
            "live.stopped_summary",
            "live_ended",
            payload,
        );
        emit_runtime_snapshot(host_ref.as_ref(), &state, "live.stopped_summary").await;
        host_ref.refresh_tray();
    }
}

pub(crate) async fn record_live_ended_event(
    host: Option<Arc<dyn RuntimeHost>>,
    state: &AppState,
    end_reason: &str,
    cut_off_reason: Option<String>,
    require_currently_live: bool,
) {
    let seed = {
        let mut runtime = state.runtime.lock().await;
        let Some(uid) = runtime.config.current_uid.clone() else {
            return;
        };
        if require_currently_live && !runtime.session.is_live && end_reason != "cut_off" {
            return;
        }
        let session_live_key = runtime.session.live_key.clone();
        let session_live_time = runtime.session.live_time.clone();
        let Some(user) = runtime.config.users.get_mut(&uid) else {
            return;
        };
        let existing = user.last_stop_live_summary.clone();
        let mut live_key = session_live_key
            .or_else(|| user.live_key.clone())
            .unwrap_or_default();
        if live_key.is_empty() {
            if let Some(prev) = existing.as_ref() {
                if end_reason == "cut_off" && prev.end_reason == "remote_stop" {
                    live_key = prev.live_key.clone();
                }
            }
        }
        if !should_replace_stop_summary(existing.as_ref(), &live_key, end_reason) {
            return;
        }
        let mut start_time = parse_live_time_ts(&session_live_time);
        let mut end_time = jiff::Timestamp::now().as_second();
        let mut inherited_stats = None;
        if let Some(prev) = existing.as_ref() {
            if prev.live_key == live_key
                && prev.end_reason == "remote_stop"
                && end_reason == "cut_off"
            {
                if start_time == 0 {
                    start_time = prev.start_time;
                }
                if prev.end_time > 0 {
                    end_time = prev.end_time;
                }
                inherited_stats = prev.stats.clone();
            }
        }
        let summary = StopLiveSummaryRecord {
            live_key,
            title: user.last_title.clone(),
            start_time,
            end_time,
            end_reason: end_reason.to_string(),
            cut_off_reason,
            stats: inherited_stats,
        };
        let cookie = user.cookie.clone();
        user.live_key = None;
        user.sub_session_key = None;
        user.stream_info = None;
        user.last_stop_live_summary = Some(summary.clone());

        runtime.session.is_live = false;
        runtime.session.live_status = Some(LIVE_STATUS_OFFLINE);
        runtime.session.stream_info = None;
        runtime.local_live_transition_uid = None;
        runtime.local_live_transition_is_live = None;
        runtime.local_live_transition_at = 0;
        clear_live_session_identity(&mut runtime.session);
        save_config(&state.config_path, &runtime.config, &state.master_key);
        (uid, cookie, summary)
    };

    finalize_stop_summary_with_seed(host, state.clone(), seed.0, seed.1, seed.2).await;
}

pub(crate) async fn stop_live_inner(
    host: &Arc<dyn RuntimeHost>,
    state: &AppState,
) -> CmdResult {
    let (room_id, csrf, cookie, expected_live_key, expected_sub_session_key) = {
        let runtime = state.runtime.lock().await;
        let (_, room_id, csrf, cookie) = resolve_current_auth_context(&runtime)?;
        (
            room_id,
            csrf,
            cookie,
            runtime.session.live_key.clone(),
            runtime.session.sub_session_key.clone(),
        )
    };
    if room_id.is_empty() {
        return Err("i18n.live.error.room_id_missing".into());
    }
    if csrf.is_empty() {
        return Err("i18n.live.error.csrf_missing".into());
    }
    if cookie.trim().is_empty() {
        return Err("i18n.account.error.local_credential_empty".into());
    }
    let form = build_signed_stop_live_form(state, &room_id, &csrf).await;

    let value = state
        .client
        .post_form_with_profile(
            &endpoints::live_api("/room/v1/Room/stopLive"),
            &form,
            &cookie,
            RequestProfile::App,
        )
        .await
        .map_err(|error| error.to_string())?;
    let code = value["code"].as_i64().unwrap_or(-1);
    if code == 0 {
        let (live_control_mode, obs_ws_url, obs_ws_password, stop_command_template) = {
            let runtime = state.runtime.lock().await;
            (
                normalize_live_control_mode(&runtime.config.live_control_mode).to_string(),
                runtime.config.obs_ws_url.clone(),
                runtime.config.obs_ws_password.clone(),
                runtime.config.on_live_stop_command.clone(),
            )
        };
        let empty_context = empty_command_template_context();
        let linkage_result = match live_control_mode.as_str() {
            "obs_ws" => obs_ws_stop_stream(&obs_ws_url, &obs_ws_password).await,
            "command" => {
                if stop_command_template.trim().is_empty() {
                    Err("i18n.live.error.command_stop_template_missing".to_string())
                } else {
                    match apply_command_template(&stop_command_template, &empty_context) {
                        Ok(command) => spawn_shell_command(&command).await,
                        Err(err) => Err(err),
                    }
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = linkage_result {
            log::warn!("[live][stop] linkage failed: {error}");
        }

        let response_sub_session_key = value["data"]["sub_session_key"]
            .as_str()
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| item.to_string());

        let (
            ended_uid,
            ended_title,
            ended_live_key,
            ended_start_time,
            end_time,
            session_snapshot,
        ) = {
            let mut runtime = state.runtime.lock().await;
            let current_live_key = runtime.session.live_key.clone();
            let current_sub_session_key = runtime.session.sub_session_key.clone();
            let response_session_consistent =
                match (&expected_sub_session_key, &response_sub_session_key) {
                    (Some(expected), Some(actual)) => expected == actual,
                    _ => true,
                };
            let same_session = current_live_key == expected_live_key
                && current_sub_session_key == expected_sub_session_key
                && response_session_consistent;
            if !same_session {
                let has_expected_identity = expected_live_key.as_deref().is_some()
                    || expected_sub_session_key.as_deref().is_some();
                let mut reclaimed_user_count = 0usize;
                if has_expected_identity {
                    for user in runtime.config.users.values_mut() {
                        if user.live_key.as_deref() == expected_live_key.as_deref()
                            && user.sub_session_key.as_deref()
                                == expected_sub_session_key.as_deref()
                        {
                            user.live_key = None;
                            user.sub_session_key = None;
                            reclaimed_user_count += 1;
                        }
                    }
                }
                if reclaimed_user_count > 0 {
                    save_config(&state.config_path, &runtime.config, &state.master_key);
                }
                log::info!(
                    "[live][stop] session identity changed during stop, skip local session override, reclaimed_user_count={reclaimed_user_count}"
                );
                return Ok(wrap_ok(json!({
                    "session_consistent": false,
                    "reclaimed_user_count": reclaimed_user_count
                })));
            }

            let ended_live_key = current_live_key
                .or_else(|| {
                    runtime
                        .config
                        .current_uid
                        .as_ref()
                        .and_then(|uid| runtime.config.users.get(uid))
                        .and_then(|user| user.live_key.clone())
                })
                .unwrap_or_default();
            let ended_start_time = parse_live_time_ts(&runtime.session.live_time);
            let end_time = jiff::Timestamp::now().as_second();
            let ended_uid = runtime.config.current_uid.clone().unwrap_or_default();
            let mut ended_title = String::new();

            runtime.session.is_live = false;
            runtime.session.live_status = Some(LIVE_STATUS_OFFLINE);
            runtime.session.stream_info = None;
            runtime.local_live_transition_uid = if ended_uid.is_empty() {
                None
            } else {
                Some(ended_uid.clone())
            };
            runtime.local_live_transition_is_live = Some(false);
            runtime.local_live_transition_at = end_time;
            clear_live_session_identity(&mut runtime.session);
            let stop_summary_seed = StopLiveSummaryRecord {
                live_key: ended_live_key.clone(),
                title: ended_title.clone(),
                start_time: ended_start_time,
                end_time,
                end_reason: "manual".to_string(),
                cut_off_reason: None,
                stats: None,
            };
            if let Some(user) = runtime.config.users.get_mut(&ended_uid) {
                clear_user_auth_flags(user);
                ended_title = user.last_title.clone();
                user.live_key = None;
                user.sub_session_key = None;
                user.stream_info = None;
                user.last_stop_live_summary = Some(StopLiveSummaryRecord {
                    title: ended_title.clone(),
                    ..stop_summary_seed.clone()
                });
            }
            let session_snapshot = runtime.session.clone();
            save_config(&state.config_path, &runtime.config, &state.master_key);
            (
                ended_uid,
                ended_title,
                ended_live_key,
                ended_start_time,
                end_time,
                session_snapshot,
            )
        };

        let stop_summary = StopLiveSummaryRecord {
            live_key: ended_live_key.clone(),
            title: ended_title,
            start_time: ended_start_time,
            end_time,
            end_reason: "manual".to_string(),
            cut_off_reason: None,
            stats: None,
        };
        if !ended_uid.is_empty() && !ended_live_key.trim().is_empty() {
            let host_bg = Arc::clone(host);
            let state_bg = state.clone();
            let cookie_bg = cookie.clone();
            let summary_bg = stop_summary.clone();
            tokio::spawn(async move {
                finalize_stop_summary_with_seed(
                    Some(host_bg),
                    state_bg,
                    ended_uid,
                    cookie_bg,
                    summary_bg,
                )
                .await;
            });
        }
        Ok(wrap_ok(json!({
            "session_consistent": true,
            "stop_summary": stop_summary,
            "session": session_snapshot
        })))
    } else {
        if is_auth_invalid_code(code) {
            mark_current_user_login_invalid(
                state,
                &format!("stop_live code={code}, msg={}", error_message(&value, "")),
            )
            .await;
            return Err("i18n.common.login_expired_relogin".into());
        }
        Err(error_message(&value, "i18n.live.error.stop_live_failed"))
    }
}

pub async fn start_live_flow_inner(host: &Arc<dyn RuntimeHost>, state: &AppState) -> CmdResult {
    match preflight_update_pre_live_info(state).await {
        Ok(preflight) => {
            emit_studio_state_event(host.as_ref(), "live.preflight", "start_live_flow_inner", preflight);
        }
        Err(error) => {
            emit_studio_state_event(
                host.as_ref(),
                "live.preflight",
                "start_live_flow_inner",
                json!({
                    "ok": false,
                    "error": error
                }),
            );
            return Err(error);
        }
    }

    let start_result = start_live_inner(host, state).await?;
    let code = start_result["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        emit_studio_state_event(
            host.as_ref(),
            "live.flow",
            "start_live_flow_inner",
            json!({
                "action": "start",
                "ok": false,
                "code": code
            }),
        );
        return Ok(start_result);
    }

    let (tts_enabled, recent_areas, session_snapshot) = {
        let stream_info_val = start_result["data"].clone();
        let mut runtime = state.runtime.lock().await;
        let tts_enabled = runtime.config.tts_enabled;
        runtime.session.stream_info = Some(stream_info_val.clone());
        let mut recent_areas = Vec::new();
        if let Some(uid) = runtime.config.current_uid.clone() {
            if let Some(user) = runtime.config.users.get_mut(&uid) {
                user.stream_info = Some(stream_info_val);
                recent_areas = user.recent_areas.clone();
            }
        }
        let session_snapshot = runtime.session.clone();
        save_config(&state.config_path, &runtime.config, &state.master_key);
        (tts_enabled, recent_areas, session_snapshot)
    };
    if tts_enabled {
        openblive_tts::warmup_tts();
    }

    let response = wrap_ok(json!({
        "stream_info": start_result["data"].clone(),
        "session": session_snapshot,
        "danmu_monitor_started": false,
        "danmu_monitor_msg": "",
        "recent_areas": recent_areas,
    }));
    emit_studio_state_event(
        host.as_ref(),
        "live.flow",
        "start_live_flow_inner",
        json!({
            "action": "start",
            "ok": true,
            "code": 0,
            "danmu_monitor_started": false,
        }),
    );
    emit_runtime_snapshot(host.as_ref(), state, "start_live_flow_inner").await;
    host.refresh_tray();

    let host_for_danmu = Arc::clone(host);
    let state_for_danmu = state.clone();
    tokio::spawn(async move {
        match start_danmu_monitor_inner(&host_for_danmu, &state_for_danmu).await {
            Ok(danmu_result) => {
                let started = danmu_result["started"].as_bool().unwrap_or(false);
                let msg = danmu_result["msg"].as_str().unwrap_or("");
                log::info!(
                    "[live][danmu] async start after start_live: started={started}, msg={msg}"
                );
            }
            Err(error) => {
                log::warn!("[live][danmu] async start after start_live failed: {error}");
            }
        }
        emit_runtime_snapshot(
            host_for_danmu.as_ref(),
            &state_for_danmu,
            "start_live_flow_inner.danmu",
        )
        .await;
    });

    Ok(response)
}

pub async fn stop_live_flow_inner(host: &Arc<dyn RuntimeHost>, state: &AppState) -> CmdResult {
    let stop_result = stop_live_inner(host, state).await?;
    let code = stop_result["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        emit_studio_state_event(
            host.as_ref(),
            "live.flow",
            "stop_live_flow_inner",
            json!({
                "action": "stop",
                "ok": false,
                "code": code
            }),
        );
        return Ok(stop_result);
    }
    let session_consistent = stop_result["data"]["session_consistent"]
        .as_bool()
        .unwrap_or(true);
    if !session_consistent {
        let synced_session = sync_live_status_runtime(state).await;
        let synced_live_status =
            resolve_live_status(synced_session.live_status, synced_session.is_live);
        let synced_is_live = is_live_or_round_status(synced_live_status);
        let response = wrap_ok(json!({
            "live_stopped": !synced_is_live,
            "danmu_monitor_stopped": false,
            "danmu_monitor_msg": "",
            "session_consistent": false,
            "sync_fallback_applied": true
        }));
        emit_studio_state_event(
            host.as_ref(),
            "live.flow",
            "stop_live_flow_inner",
            json!({
                "action": "stop",
                "ok": true,
                "code": 0,
                "session_consistent": false,
                "sync_fallback_applied": true,
                "danmu_monitor_stopped": false,
            }),
        );
        emit_runtime_snapshot(host.as_ref(), state, "stop_live_flow_inner").await;
        host.refresh_tray();
        return Ok(response);
    }

    let stop_summary = stop_result["data"]["stop_summary"].clone();
    let stop_session = stop_result["data"]["session"].clone();
    let response = wrap_ok(json!({
        "live_stopped": true,
        "danmu_monitor_stopped": false,
        "danmu_monitor_msg": "",
        "session_consistent": true,
        "stop_summary": stop_summary,
        "session": stop_session
    }));
    emit_studio_state_event(
        host.as_ref(),
        "live.stopped_summary",
        "stop_live_flow_inner",
        stop_result["data"]["stop_summary"].clone(),
    );
    emit_studio_state_event(
        host.as_ref(),
        "live.flow",
        "stop_live_flow_inner",
        json!({
            "action": "stop",
            "ok": true,
            "code": 0,
            "session_consistent": true,
            "danmu_monitor_stopped": false,
        }),
    );
    emit_runtime_snapshot(host.as_ref(), state, "stop_live_flow_inner").await;
    host.refresh_tray();
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::{parse_live_time_ts, select_srt_speed_test_ip, should_replace_stop_summary};
    use openblive_core::models::StopLiveSummaryRecord;
    use serde_json::json;

    #[test]
    fn select_srt_speed_test_ip_supports_srt_and_rtmpsrt_nodes() {
        let srt_resp = json!({
            "code": 0,
            "data": {
                "nodes": [
                    { "protocol": "rtmp", "ip": "1.1.1.1", "addr": "rtmp://1.1.1.1/live/" },
                    { "protocol": "srt", "ip": "2.2.2.2", "addr": "srt://2.2.2.2:6000" }
                ]
            }
        });
        assert_eq!(select_srt_speed_test_ip(&srt_resp).as_deref(), Some("2.2.2.2"));

        let rtmpsrt_resp = json!({
            "code": 0,
            "data": {
                "nodes": [
                    { "protocol": "RTMPSRT", "ip": "3.3.3.3", "addr": "rtmpsrt://3.3.3.3:7000" }
                ]
            }
        });
        assert_eq!(select_srt_speed_test_ip(&rtmpsrt_resp).as_deref(), Some("3.3.3.3"));

        let empty_addr_resp = json!({
            "code": 0,
            "data": {
                "nodes": [
                    { "protocol": "srt", "ip": "4.4.4.4", "addr": "" }
                ]
            }
        });
        assert_eq!(select_srt_speed_test_ip(&empty_addr_resp).as_deref(), Some("4.4.4.4"));

        let rtmp_only_resp = json!({
            "code": 0,
            "data": {
                "nodes": [
                    { "protocol": "rtmp", "ip": "5.5.5.5", "addr": "rtmp://5.5.5.5/live/" }
                ]
            }
        });
        assert_eq!(select_srt_speed_test_ip(&rtmp_only_resp), None);

        let missing_ip_resp = json!({
            "code": 0,
            "data": {
                "nodes": [
                    { "protocol": "srt", "ip": "   ", "addr": "srt://6.6.6.6:6000" },
                    { "protocol": "srt", "addr": "srt://7.7.7.7:6000" }
                ]
            }
        });
        assert_eq!(select_srt_speed_test_ip(&missing_ip_resp), None);
    }

    #[test]
    fn parses_live_time_timestamps_and_datetime_strings() {
        assert_eq!(parse_live_time_ts("1700000000"), 1700000000);
        assert_eq!(parse_live_time_ts("2023-11-15 06:13:20"), 1700000000);
        assert_eq!(parse_live_time_ts(""), 0);
        assert_eq!(parse_live_time_ts("invalid"), 0);
    }

    #[test]
    fn stop_summary_replacement_respects_precedence() {
        let manual = StopLiveSummaryRecord {
            live_key: "k1".into(),
            end_reason: "manual".into(),
            ..Default::default()
        };
        assert!(!should_replace_stop_summary(Some(&manual), "k1", "remote_stop"));
        assert!(should_replace_stop_summary(Some(&manual), "k2", "remote_stop"));

        let remote = StopLiveSummaryRecord {
            live_key: "k1".into(),
            end_reason: "remote_stop".into(),
            ..Default::default()
        };
        assert!(should_replace_stop_summary(Some(&remote), "k1", "cut_off"));

        let cut_off = StopLiveSummaryRecord {
            live_key: "k1".into(),
            end_reason: "cut_off".into(),
            ..Default::default()
        };
        assert!(!should_replace_stop_summary(Some(&cut_off), "k1", "remote_stop"));
    }
}
