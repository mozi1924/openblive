use super::stream::{is_srt_protocol, StreamEndpoint};

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use tokio::process::Command;
use tokio::sync::Mutex as AsyncMutex;

use tokio_tungstenite::tungstenite::Message;
use url::Url;

#[derive(Clone)]
pub(crate) struct CommandTemplateContext {
    pub(crate) server: String,
    pub(crate) stream_code: String,
    pub(crate) stream_url: String,
    pub(crate) protocol: String,
}

pub(crate) use super::common::normalize_live_control_mode;

pub(crate) fn build_command_template_context(primary: &StreamEndpoint) -> CommandTemplateContext {
    CommandTemplateContext {
        server: primary.addr.clone(),
        stream_code: primary.code.clone(),
        stream_url: primary.full_url.clone(),
        protocol: primary.protocol.clone(),
    }
}

pub(crate) fn empty_command_template_context() -> CommandTemplateContext {
    CommandTemplateContext {
        server: String::new(),
        stream_code: String::new(),
        stream_url: String::new(),
        protocol: String::new(),
    }
}

fn is_srt_context(context: &CommandTemplateContext) -> bool {
    let server_lower = context.server.trim().to_ascii_lowercase();
    is_srt_protocol(&context.protocol)
        || server_lower.starts_with("srt://")
        || server_lower.starts_with("rtmpsrt://")
}

fn extract_host_from_push_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(url) = Url::parse(trimmed) {
        if let Some(host) = url.host_str() {
            let host = host.trim();
            if !host.is_empty() {
                return Some(host.to_string());
            }
        }
    }
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let authority = without_scheme.split('/').next().unwrap_or("").trim();
    let host_with_port = authority.rsplit('@').next().unwrap_or(authority).trim();
    let host = host_with_port.split(':').next().unwrap_or("").trim();
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

pub(crate) fn resolve_obs_stream_settings(
    context: &CommandTemplateContext,
) -> Result<(String, String), String> {
    if is_srt_context(context) {
        let full_url = if !context.stream_url.trim().is_empty() {
            context.stream_url.trim()
        } else {
            context.server.trim()
        };
        if full_url.is_empty() {
            return Err("i18n.live.error.obs_stream_context_missing".to_string());
        }
        if full_url.to_ascii_lowercase().starts_with("rtmpsrt://") {
            return Err("i18n.live.error.obs_rtmpsrt_unsupported".to_string());
        }
        return Ok((full_url.to_string(), String::new()));
    }

    let server = context.server.trim();
    let key = context.stream_code.trim();
    if server.is_empty() || key.is_empty() {
        return Err("i18n.live.error.obs_stream_context_missing".to_string());
    }
    Ok((server.to_string(), key.to_string()))
}

pub(crate) fn build_primary_push_fallback_context(
    context: &CommandTemplateContext,
    custom_push_url: Option<&str>,
) -> Option<CommandTemplateContext> {
    if is_srt_context(context) {
        return None;
    }
    let fallback_host = custom_push_url
        .and_then(extract_host_from_push_url)
        .unwrap_or_else(|| OBS_PRIMARY_PUSH_HOST.to_string());
    let next_server = rewrite_stream_server_host(&context.server, &fallback_host)?;
    let next_stream_url = rewrite_stream_server_host(&context.stream_url, &fallback_host)
        .unwrap_or_else(|| {
            if context.stream_code.trim().is_empty() {
                next_server.clone()
            } else {
                format!("{}{}", next_server, context.stream_code)
            }
        });
    Some(CommandTemplateContext {
        server: next_server,
        stream_url: next_stream_url,
        stream_code: context.stream_code.clone(),
        protocol: context.protocol.clone(),
    })
}

fn is_safe_template_value(value: &str) -> bool {
    value.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                '/' | '.' | ':' | '=' | '?' | '&' | '_' | '-' | '%' | '+' | '~' | ',' | '@'
            )
    })
}

fn contains_deprecated_stream_key_placeholder(raw: &str) -> bool {
    raw.contains("{stream_key}") || raw.contains("{{stream_key}}") || raw.contains("${stream_key}")
}

pub(crate) fn apply_command_template(
    raw: &str,
    context: &CommandTemplateContext,
) -> Result<String, String> {
    if contains_deprecated_stream_key_placeholder(raw) {
        return Err("i18n.live.error.command_template_stream_key_removed".to_string());
    }

    let variables = [
        ("server", context.server.as_str()),
        ("stream_code", context.stream_code.as_str()),
        ("stream_url", context.stream_url.as_str()),
        ("protocol", context.protocol.as_str()),
    ];
    for (name, value) in variables {
        if !is_safe_template_value(value) {
            return Err(format!(
                "Unsafe characters detected in command template variable: {name}"
            ));
        }
    }

    let mut cmd = raw.to_string();
    let replacements = [
        ("{{server}}", context.server.as_str()),
        ("{server}", context.server.as_str()),
        ("${server}", context.server.as_str()),
        ("{{stream_code}}", context.stream_code.as_str()),
        ("{stream_code}", context.stream_code.as_str()),
        ("${stream_code}", context.stream_code.as_str()),
        ("{{stream_url}}", context.stream_url.as_str()),
        ("{stream_url}", context.stream_url.as_str()),
        ("${stream_url}", context.stream_url.as_str()),
        ("{{protocol}}", context.protocol.as_str()),
        ("{protocol}", context.protocol.as_str()),
        ("${protocol}", context.protocol.as_str()),
    ];
    for (from, to) in replacements {
        cmd = cmd.replace(from, to);
    }
    Ok(cmd)
}

pub(crate) async fn spawn_shell_command(raw_command: &str) -> Result<(), String> {
    let command = raw_command.trim();
    if command.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    let mut child = Command::new("cmd")
        .arg("/C")
        .arg(command)
        .spawn()
        .map_err(|error| format!("i18n.live.error.spawn_command_failed: {error}"))?;

    #[cfg(not(target_os = "windows"))]
    let mut child = Command::new("sh")
        .arg("-lc")
        .arg(command)
        .spawn()
        .map_err(|error| format!("i18n.live.error.spawn_command_failed: {error}"))?;

    tokio::spawn(async move {
        if let Err(error) = child.wait().await {
            log::warn!("[live][command] command process wait failed: {error}");
        }
    });
    Ok(())
}

pub(crate) async fn spawn_shell_command_checked(raw_command: &str) -> Result<(), String> {
    let command = raw_command.trim();
    if command.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    let mut child = Command::new("cmd")
        .arg("/C")
        .arg(command)
        .spawn()
        .map_err(|error| format!("i18n.live.error.spawn_command_failed: {error}"))?;

    #[cfg(not(target_os = "windows"))]
    let mut child = Command::new("sh")
        .arg("-lc")
        .arg(command)
        .spawn()
        .map_err(|error| format!("i18n.live.error.spawn_command_failed: {error}"))?;

    let status = child
        .wait()
        .await
        .map_err(|error| format!("i18n.live.error.command_process_wait_failed: {error}"))?;
    if status.success() {
        return Ok(());
    }
    let code_text = status
        .code()
        .map(|code| code.to_string())
        .unwrap_or_else(|| "SIGNAL".to_string());
    Err(format!(
        "i18n.live.error.command_process_exit_non_zero:{code_text}"
    ))
}

static OBS_REQUEST_ID: AtomicU64 = AtomicU64::new(1);
static OBS_LINKAGE_LOCK: OnceLock<AsyncMutex<()>> = OnceLock::new();
pub(crate) const OBS_PRIMARY_PUSH_HOST: &str = "live-push.bilivideo.com";

fn obs_next_request_id() -> String {
    format!("obs-{}", OBS_REQUEST_ID.fetch_add(1, Ordering::Relaxed))
}

fn obs_linkage_lock() -> &'static AsyncMutex<()> {
    OBS_LINKAGE_LOCK.get_or_init(|| AsyncMutex::new(()))
}

pub(crate) fn rewrite_stream_server_host(server: &str, next_host: &str) -> Option<String> {
    let trimmed = server.trim();
    if trimmed.is_empty() || next_host.trim().is_empty() {
        return None;
    }

    if let Ok(mut url) = Url::parse(trimmed) {
        let current_host = url.host_str()?.to_string();
        if current_host.eq_ignore_ascii_case(next_host) {
            return None;
        }
        if url.set_host(Some(next_host)).is_err() {
            return None;
        }
        let _ = url.set_port(None);
        return Some(url.to_string());
    }

    let (scheme, rest) = trimmed.split_once("://")?;
    if scheme.trim().is_empty() || rest.trim().is_empty() {
        return None;
    }
    let slash_index = rest.find('/').unwrap_or(rest.len());
    let suffix = &rest[slash_index..];
    let authority = &rest[..slash_index];
    if authority.is_empty() {
        return None;
    }
    let host_with_port = authority.rsplit('@').next().unwrap_or(authority);
    let host_only = host_with_port.split(':').next().unwrap_or(host_with_port);
    if host_only.eq_ignore_ascii_case(next_host) {
        return None;
    }
    Some(format!("{scheme}://{next_host}{suffix}"))
}

fn obs_compute_auth(password: &str, salt: &str, challenge: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(format!("{password}{salt}"));
    let secret = base64::engine::general_purpose::STANDARD.encode(hasher.finalize());

    let mut hasher2 = Sha256::new();
    hasher2.update(format!("{secret}{challenge}"));
    base64::engine::general_purpose::STANDARD.encode(hasher2.finalize())
}

async fn obs_wait_message<S>(read: &mut S, label: &str) -> Result<serde_json::Value, String>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let Some(result) = read.next().await else {
        return Err(format!("i18n.live.error.obs_ws_closed({label})"));
    };
    let message = result
        .map_err(|error| format!("i18n.live.error.obs_ws_receive_failed({label}): {error}"))?;
    match message {
        Message::Text(text) => serde_json::from_str::<serde_json::Value>(&text)
            .map_err(|error| format!("i18n.live.error.obs_ws_json_parse_failed({label}): {error}")),
        Message::Binary(bytes) => {
            serde_json::from_slice::<serde_json::Value>(&bytes).map_err(|error| {
                format!("i18n.live.error.obs_ws_binary_json_parse_failed({label}): {error}")
            })
        }
        Message::Close(frame) => Err(format!(
            "i18n.live.error.obs_ws_closed_by_peer({label}): {:?}",
            frame
        )),
        _ => Err(format!("i18n.live.error.obs_ws_non_json_frame({label})")),
    }
}

async fn obs_send_request<S>(
    write: &mut S,
    request_type: &str,
    request_data: serde_json::Value,
) -> Result<String, String>
where
    S: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let request_id = obs_next_request_id();
    let packet = json!({
        "op": 6,
        "d": {
            "requestType": request_type,
            "requestId": request_id,
            "requestData": request_data
        }
    });
    write
        .send(Message::Text(packet.to_string().into()))
        .await
        .map_err(|error| {
            format!("i18n.live.error.obs_ws_request_send_failed({request_type}): {error}")
        })?;
    Ok(request_id)
}

async fn obs_wait_request_response<S>(
    read: &mut S,
    expected_request_id: &str,
    request_type: &str,
) -> Result<serde_json::Value, String>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let value = obs_wait_message(read, request_type).await?;
        let op = value["op"].as_i64().unwrap_or(-1);
        if op != 7 {
            continue;
        }
        let response_id = value["d"]["requestId"].as_str().unwrap_or_default();
        if response_id != expected_request_id {
            continue;
        }
        let result = value["d"]["requestStatus"]["result"]
            .as_bool()
            .unwrap_or(false);
        if result {
            return Ok(value);
        }
        let code = value["d"]["requestStatus"]["code"].as_i64().unwrap_or(-1);
        let comment = value["d"]["requestStatus"]["comment"]
            .as_str()
            .unwrap_or("Unknown error");
        return Err(format!(
            "i18n.live.error.obs_ws_request_failed({request_type}) code={code}: {comment}"
        ));
    }
}



async fn obs_apply_stream_settings<S1, S2>(
    write: &mut S1,
    read: &mut S2,
    server: &str,
    key: &str,
) -> Result<(), String>
where
    S1: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
    S2: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let set_req_id = obs_send_request(
        write,
        "SetStreamServiceSettings",
        json!({
            "streamServiceType": "rtmp_custom",
            "streamServiceSettings": {
                "server": server,
                "key": key
            }
        }),
    )
    .await?;
    obs_wait_request_response(read, &set_req_id, "SetStreamServiceSettings").await?;
    Ok(())
}

async fn obs_start_stream<S1, S2>(write: &mut S1, read: &mut S2) -> Result<(), String>
where
    S1: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
    S2: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let start_req_id = obs_send_request(write, "StartStream", json!({})).await?;
    obs_wait_request_response(read, &start_req_id, "StartStream").await?;
    Ok(())
}

async fn obs_stop_stream<S1, S2>(write: &mut S1, read: &mut S2) -> Result<(), String>
where
    S1: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
    S2: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let stop_req_id = obs_send_request(write, "StopStream", json!({})).await?;
    obs_wait_request_response(read, &stop_req_id, "StopStream").await?;
    Ok(())
}


async fn obs_identify<S1, S2>(write: &mut S1, read: &mut S2, password: &str) -> Result<(), String>
where
    S1: futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
    S2: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let hello = obs_wait_message(read, "hello").await?;
    if hello["op"].as_i64().unwrap_or(-1) != 0 {
        return Err("i18n.live.error.obs_ws_protocol_hello_missing".to_string());
    }

    let rpc_version = hello["d"]["rpcVersion"].as_i64().unwrap_or(1);
    let mut identify = json!({
        "op": 1,
        "d": { "rpcVersion": rpc_version }
    });
    if let Some(auth_obj) = hello["d"]["authentication"].as_object() {
        let challenge = auth_obj
            .get("challenge")
            .and_then(|item| item.as_str())
            .unwrap_or_default();
        let salt = auth_obj
            .get("salt")
            .and_then(|item| item.as_str())
            .unwrap_or_default();
        identify["d"]["authentication"] = json!(obs_compute_auth(password, salt, challenge));
    }
    write
        .send(Message::Text(identify.to_string().into()))
        .await
        .map_err(|error| format!("i18n.live.error.obs_ws_identify_send_failed: {error}"))?;

    loop {
        let identified = obs_wait_message(read, "identify").await?;
        if identified["op"].as_i64().unwrap_or(-1) == 2 {
            break;
        }
    }

    Ok(())
}

fn ensure_tls_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

pub(crate) async fn obs_ws_start_stream(
    url: &str,
    password: &str,
    context: &CommandTemplateContext,
) -> Result<(), String> {
    let (server, key) = resolve_obs_stream_settings(context)?;
    let _obs_linkage_guard = obs_linkage_lock().lock().await;
    ensure_tls_provider();
    let (ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|error| format!("i18n.live.error.obs_ws_connect_failed: {error}"))?;
    let (mut write, mut read) = ws.split();
    obs_identify(&mut write, &mut read, password).await?;

    obs_apply_stream_settings(&mut write, &mut read, &server, &key).await?;
    obs_start_stream(&mut write, &mut read).await?;
    Ok(())
}

pub(crate) async fn obs_ws_stop_stream(url: &str, password: &str) -> Result<(), String> {
    let _obs_linkage_guard = obs_linkage_lock().lock().await;
    ensure_tls_provider();
    let (ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|error| format!("i18n.live.error.obs_ws_connect_failed: {error}"))?;
    let (mut write, mut read) = ws.split();
    obs_identify(&mut write, &mut read, password).await?;

    obs_stop_stream(&mut write, &mut read).await?;
    Ok(())
}

pub async fn obs_ws_probe(url: &str, password: &str) -> Result<(), String> {
    let _obs_linkage_guard = obs_linkage_lock().lock().await;
    ensure_tls_provider();
    let (ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|error| format!("i18n.live.error.obs_ws_connect_failed: {error}"))?;
    let (mut write, mut read) = ws.split();
    obs_identify(&mut write, &mut read, password).await?;

    let req_id = obs_send_request(&mut write, "GetStreamStatus", json!({})).await?;
    obs_wait_request_response(&mut read, &req_id, "GetStreamStatus").await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        apply_command_template, build_command_template_context,
        build_primary_push_fallback_context, resolve_obs_stream_settings,
        rewrite_stream_server_host, CommandTemplateContext, StreamEndpoint,
    };

    fn demo_context() -> CommandTemplateContext {
        CommandTemplateContext {
            server: "rtmp://example.com/live".to_string(),
            stream_code: "?streamname=live_1_2&key=key_abc-123".to_string(),
            stream_url: "rtmp://example.com/live?streamname=live_1_2&key=key_abc-123".to_string(),
            protocol: "rtmp".to_string(),
        }
    }

    #[test]
    fn apply_command_template_replaces_placeholders() {
        let context = demo_context();
        let output = apply_command_template("ffmpeg -re -i in.mp4 -f flv {stream_url}", &context)
            .expect("template should be valid");
        assert_eq!(
            output,
            "ffmpeg -re -i in.mp4 -f flv rtmp://example.com/live?streamname=live_1_2&key=key_abc-123"
        );
    }

    #[test]
    fn apply_command_template_rejects_unsafe_value() {
        let mut context = demo_context();
        context.stream_code = "abc;rm -rf /".to_string();
        let err = apply_command_template("{stream_code}", &context)
            .expect_err("unsafe template variable must be rejected");
        assert!(err.contains("stream_code"));
    }

    #[test]
    fn apply_command_template_rejects_deprecated_stream_key_placeholder() {
        let context = demo_context();
        let err = apply_command_template("{stream_key}", &context)
            .expect_err("deprecated stream_key placeholder should be rejected");
        assert_eq!(err, "i18n.live.error.command_template_stream_key_removed");
    }

    #[test]
    fn build_command_template_context_uses_code_as_fallback() {
        let endpoint = StreamEndpoint {
            addr: "rtmp://localhost/live".to_string(),
            code: "?streamname=live_1_2&key=abc".to_string(),
            full_url: "rtmp://localhost/live?streamname=live_1_2&key=abc".to_string(),
            protocol: "rtmp".to_string(),
        };
        let context = build_command_template_context(&endpoint);
        assert_eq!(context.stream_code, endpoint.code);
    }

    #[test]
    fn rewrite_stream_server_host_replaces_host_keeps_scheme_and_path() {
        let result = rewrite_stream_server_host(
            "rtmp://tx-push-live.bilivideo.com/live-bvc",
            "live-push.bilivideo.com",
        )
        .expect("fallback server should be built");
        assert_eq!(result, "rtmp://live-push.bilivideo.com/live-bvc");
    }

    #[test]
    fn rewrite_stream_server_host_returns_none_when_host_unchanged() {
        let result = rewrite_stream_server_host(
            "rtmps://live-push.bilivideo.com/live-bvc",
            "live-push.bilivideo.com",
        );
        assert!(result.is_none());
    }

    #[test]
    fn build_primary_push_fallback_context_rewrites_server_and_stream_url() {
        let context = CommandTemplateContext {
            server: "rtmp://tx-push-live.bilivideo.com/live-bvc".to_string(),
            stream_code: "?streamname=live_1_2&key=abc".to_string(),
            stream_url: "rtmp://tx-push-live.bilivideo.com/live-bvc?streamname=live_1_2&key=abc"
                .to_string(),
            protocol: "rtmp".to_string(),
        };
        let fallback = build_primary_push_fallback_context(&context, None)
            .expect("fallback context should exist");
        assert_eq!(fallback.server, "rtmp://live-push.bilivideo.com/live-bvc");
        assert_eq!(
            fallback.stream_url,
            "rtmp://live-push.bilivideo.com/live-bvc?streamname=live_1_2&key=abc"
        );
        assert_eq!(fallback.stream_code, context.stream_code);

        let custom_fallback = build_primary_push_fallback_context(
            &context,
            Some("rtmp://custom-push.example.com/live-bvc/"),
        )
        .expect("custom fallback context should exist");
        assert_eq!(
            custom_fallback.server,
            "rtmp://custom-push.example.com/live-bvc"
        );
        assert_eq!(
            custom_fallback.stream_url,
            "rtmp://custom-push.example.com/live-bvc?streamname=live_1_2&key=abc"
        );
    }

    #[test]
    fn build_primary_push_fallback_context_skips_srt_and_rtmpsrt() {
        let srt_context = CommandTemplateContext {
            server: "srt://srt.example.com:6000".to_string(),
            stream_code: "streamid=#!::r=live_1".to_string(),
            stream_url: "srt://srt.example.com:6000?streamid=#!::r=live_1".to_string(),
            protocol: "srt".to_string(),
        };
        assert!(build_primary_push_fallback_context(&srt_context, None).is_none());

        let rtmpsrt_context = CommandTemplateContext {
            server: "rtmpsrt://srt.example.com:7000/live-bvc".to_string(),
            stream_code: "?key=abc".to_string(),
            stream_url: "rtmpsrt://srt.example.com:7000/live-bvc?key=abc".to_string(),
            protocol: "rtmpsrt".to_string(),
        };
        assert!(build_primary_push_fallback_context(&rtmpsrt_context, None).is_none());
    }

    #[test]
    fn resolve_obs_stream_settings_handles_rtmp_srt_and_rtmpsrt() {
        let rtmp_ok = demo_context();
        assert_eq!(
            resolve_obs_stream_settings(&rtmp_ok).unwrap(),
            (
                "rtmp://example.com/live".to_string(),
                "?streamname=live_1_2&key=key_abc-123".to_string()
            )
        );

        let mut rtmp_missing_key = demo_context();
        rtmp_missing_key.stream_code.clear();
        assert_eq!(
            resolve_obs_stream_settings(&rtmp_missing_key).unwrap_err(),
            "i18n.live.error.obs_stream_context_missing"
        );

        let srt_with_code = CommandTemplateContext {
            server: "srt://srt.example.com:6000".to_string(),
            stream_code: "streamid=#!::r=live_1".to_string(),
            stream_url: "srt://srt.example.com:6000?streamid=#!::r=live_1".to_string(),
            protocol: "srt".to_string(),
        };
        assert_eq!(
            resolve_obs_stream_settings(&srt_with_code).unwrap(),
            (
                "srt://srt.example.com:6000?streamid=#!::r=live_1".to_string(),
                String::new()
            )
        );

        let srt_empty_code = CommandTemplateContext {
            server: "srt://srt.example.com:6000?streamid=abc".to_string(),
            stream_code: String::new(),
            stream_url: String::new(),
            protocol: "srt".to_string(),
        };
        assert_eq!(
            resolve_obs_stream_settings(&srt_empty_code).unwrap(),
            (
                "srt://srt.example.com:6000?streamid=abc".to_string(),
                String::new()
            )
        );

        let rtmpsrt_ctx = CommandTemplateContext {
            server: "rtmpsrt://srt.example.com:7000/live".to_string(),
            stream_code: "?key=abc".to_string(),
            stream_url: "rtmpsrt://srt.example.com:7000/live?key=abc".to_string(),
            protocol: "rtmpsrt".to_string(),
        };
        assert_eq!(
            resolve_obs_stream_settings(&rtmpsrt_ctx).unwrap_err(),
            "i18n.live.error.obs_rtmpsrt_unsupported"
        );
    }
}
