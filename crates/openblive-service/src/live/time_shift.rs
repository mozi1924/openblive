use super::client_version::resolve_live_client_version;
use super::common::{
    clear_user_auth_flags, error_message, is_auth_invalid_code, live_platform,
    mark_current_user_login_invalid,
};
use super::session::resolve_room_scoped_auth_context;
use crate::state::AppState;
use openblive_bili::bili::livehime_sign;
use openblive_bili::client::RequestProfile;
use openblive_core::config::save_config;
use openblive_core::constants::CmdResult;
use openblive_core::endpoints;
use openblive_core::models::SetStreamTimeShiftReq;
use openblive_core::response::wrap_ok;
use serde_json::json;
use std::collections::BTreeMap;

pub async fn get_stream_time_shift(state: &AppState) -> CmdResult {
    let (_uid, room_id, csrf, cookie) = {
        let runtime = state.runtime.lock().await;
        resolve_room_scoped_auth_context(&runtime, true)?
    };

    let (version, build, _) = resolve_live_client_version(state, false).await;
    let ts = jiff::Timestamp::now().as_second().to_string();
    let mut base = BTreeMap::new();
    base.insert("csrf".into(), csrf.clone());
    base.insert("csrf_token".into(), csrf);
    base.insert("room_id".into(), room_id);
    let signed = livehime_sign(&base, true, &version, build, &live_platform(), &ts);
    let pairs = signed
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect::<Vec<_>>();

    let value = state
        .client
        .get_json_with_profile(
            &endpoints::live_api(
                "/xlive/app-blink/v1/upStreamConfig/GetAnchorSelfStreamTimeShift",
            ),
            &pairs,
            &cookie,
            RequestProfile::App,
        )
        .await
        .map_err(|error| error.to_string())?;

    let code = value["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        if is_auth_invalid_code(code) {
            mark_current_user_login_invalid(
                state,
                &format!(
                    "get_stream_time_shift code={code}, msg={}",
                    error_message(&value, "")
                ),
            )
            .await;
            return Err("i18n.common.login_expired_relogin".into());
        }
        return Err(error_message(
            &value,
            "i18n.live.error.fetch_time_shift_failed",
        ));
    }

    let time_shift = value["data"]["time_shift"].as_i64().unwrap_or(0);
    let min_time_shift = value["data"]["min_time_shift"].as_i64().unwrap_or(0);
    let max_time_shift = value["data"]["max_time_shift"].as_i64().unwrap_or(300);

    Ok(wrap_ok(json!({
        "time_shift": time_shift,
        "min_time_shift": min_time_shift,
        "max_time_shift": max_time_shift,
    })))
}

pub async fn set_stream_time_shift(req: SetStreamTimeShiftReq, state: &AppState) -> CmdResult {
    let (_uid, room_id, csrf, cookie) = {
        let runtime = state.runtime.lock().await;
        resolve_room_scoped_auth_context(&runtime, true)?
    };

    let (version, build, _) = resolve_live_client_version(state, false).await;
    let ts = jiff::Timestamp::now().as_second().to_string();
    let mut base = BTreeMap::new();
    base.insert("csrf".into(), csrf.clone());
    base.insert("csrf_token".into(), csrf);
    base.insert("room_id".into(), room_id);
    base.insert("time_shift".into(), req.time_shift.max(0).to_string());
    let signed = livehime_sign(&base, true, &version, build, &live_platform(), &ts);

    let value = state
        .client
        .post_form_with_profile(
            &endpoints::live_api(
                "/xlive/app-blink/v1/upStreamConfig/SetAnchorSelfStreamTimeShift",
            ),
            &signed,
            &cookie,
            RequestProfile::App,
        )
        .await
        .map_err(|error| error.to_string())?;

    let code = value["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        if is_auth_invalid_code(code) {
            mark_current_user_login_invalid(
                state,
                &format!(
                    "set_stream_time_shift code={code}, msg={}",
                    error_message(&value, "")
                ),
            )
            .await;
            return Err("i18n.common.login_expired_relogin".into());
        }
        return Err(error_message(
            &value,
            "i18n.live.error.update_time_shift_failed",
        ));
    }

    let mut runtime = state.runtime.lock().await;
    if let Some(uid) = runtime.config.current_uid.clone() {
        if let Some(user) = runtime.config.users.get_mut(&uid) {
            clear_user_auth_flags(user);
        }
    }
    save_config(&state.config_path, &runtime.config, &state.master_key);

    Ok(wrap_ok(json!({ "time_shift": req.time_shift.max(0) })))
}
