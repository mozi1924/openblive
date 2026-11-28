mod auth;
mod compat;
mod constants;
mod emoticon;
mod handlers;
mod net;
mod overlay;
mod raw;
mod server;
mod types;
mod utils;

pub use net::{normalize_listen_addr, resolve_bind_addr};
pub use server::run_ws_server;
pub use types::{BoxFuture, WsServerBackend, WsServerConfig, WsServerParams};
pub use utils::now_unix_secs;

#[cfg(test)]
mod tests {
    use super::auth::is_authorized;
    use super::net::normalize_listen_addr;
    use super::overlay::sanitize_overlay_subpath;
    use super::types::{BoxFuture, WsServerBackend, WsServerRuntimeState};
    use axum::http::{HeaderMap, HeaderValue};
    use openblive_bili::client::BiliClient;
    use serde_json::Value;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::sync::broadcast;

    struct DummyBackend;

    impl WsServerBackend for DummyBackend {
        fn dispatch_action<'a>(
            &'a self,
            _action: &'a str,
            _params: Value,
        ) -> BoxFuture<'a, Result<Value, String>> {
            Box::pin(async { Ok(Value::Null) })
        }

        fn fetch_recent_danmu<'a>(&'a self) -> BoxFuture<'a, Vec<Value>> {
            Box::pin(async { Vec::new() })
        }

        fn current_room_and_cookie<'a>(&'a self) -> BoxFuture<'a, Option<(String, String)>> {
            Box::pin(async { None })
        }
    }

    fn make_state(auth_token: &str, bypass_token_for_loopback: bool) -> WsServerRuntimeState {
        let (danmu_tx, _) = broadcast::channel(8);
        WsServerRuntimeState {
            auth_token: auth_token.to_string(),
            bypass_token_for_loopback,
            danmu_tx,
            client: BiliClient::new(),
            config_path: PathBuf::from("test-config.json"),
            resource_dirs: Vec::new(),
            backend: Arc::new(DummyBackend),
        }
    }

    #[test]
    fn normalize_listen_addr_strips_scheme_and_falls_back_to_default() {
        assert_eq!(normalize_listen_addr(""), "127.0.0.1:12450");
        assert_eq!(normalize_listen_addr("   "), "127.0.0.1:12450");
        assert_eq!(
            normalize_listen_addr("http://0.0.0.0:12450/"),
            "0.0.0.0:12450"
        );
        assert_eq!(
            normalize_listen_addr("https://127.0.0.1:9000///"),
            "127.0.0.1:9000"
        );
    }

    #[test]
    fn sanitize_overlay_subpath_removes_traversal_segments() {
        assert_eq!(
            sanitize_overlay_subpath("/assets/.././main.js"),
            "assets/main.js"
        );
        assert_eq!(
            sanitize_overlay_subpath(r"\\static\img\logo.png"),
            "static/img/logo.png"
        );
        assert_eq!(sanitize_overlay_subpath("/../.."), "");
    }

    #[test]
    fn is_authorized_checks_token_header_and_loopback_bypass() {
        let loopback = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
        let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)), 8080);
        let empty_headers = HeaderMap::new();

        let open_state = make_state("", false);
        assert!(is_authorized(&empty_headers, None, remote, &open_state));

        let bypass_state = make_state("secret", true);
        assert!(is_authorized(&empty_headers, None, loopback, &bypass_state));
        assert!(!is_authorized(&empty_headers, None, remote, &bypass_state));

        let strict_state = make_state("secret", false);
        assert!(!is_authorized(&empty_headers, None, loopback, &strict_state));
        assert!(is_authorized(
            &empty_headers,
            Some("secret"),
            remote,
            &strict_state
        ));
        assert!(!is_authorized(
            &empty_headers,
            Some("wrong"),
            remote,
            &strict_state
        ));

        let mut token_headers = HeaderMap::new();
        token_headers.insert("x-openblive-token", HeaderValue::from_static("secret"));
        assert!(is_authorized(&token_headers, None, remote, &strict_state));
    }
}
