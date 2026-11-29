use std::net::IpAddr;
use std::sync::{OnceLock, RwLock};
use url::Url;

use crate::constants::{
    DEFAULT_APP_KEY, DEFAULT_APP_SEC, DEFAULT_LIVEHIME_BUILD, DEFAULT_LIVEHIME_VERSION,
    DEFAULT_LIVE_PLATFORM,
};

const DEFAULT_HOST_WWW: &str = "www.bilibili.com";
const DEFAULT_HOST_API: &str = "api.bilibili.com";
const DEFAULT_HOST_LIVE_API: &str = "api.live.bilibili.com";
const DEFAULT_HOST_PASSPORT: &str = "passport.bilibili.com";
const DEFAULT_HOST_LIVE_WEB: &str = "live.bilibili.com";
const DEFAULT_COOKIE_DOMAIN: &str = ".bilibili.com";
const DEFAULT_DANMU_HOST: &str = "broadcastlv.chat.bilibili.com";
const DEFAULT_DANMU_WSS_PORT: u64 = 2245;
const DEFAULT_HTTP_UA_SUFFIX: &str =
    "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36";

#[derive(Default, Clone)]
struct RuntimeOverrides {
    host_www: String,
    host_api: String,
    host_live_api: String,
    host_passport: String,
    host_live_web: String,
    cookie_domain: String,
    danmu_host: String,
    danmu_wss_port: u64,
    app_key: String,
    app_sec: String,
    http_user_agent: String,
    livehime_version_override: String,
    livehime_build_override: String,
    live_platform: String,
    app_buvid: String,
    live_client_version: String,
    live_client_build: u64,
}

fn runtime_overrides() -> &'static RwLock<RuntimeOverrides> {
    static VALUE: OnceLock<RwLock<RuntimeOverrides>> = OnceLock::new();
    VALUE.get_or_init(|| RwLock::new(RuntimeOverrides::default()))
}

fn env_or_default(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn normalize_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    if let Ok(url) = Url::parse(&candidate) {
        if let Some(host) = url.host_str() {
            let mut origin = format!("{}://{}", url.scheme(), host);
            if let Some(port) = url.port() {
                origin.push(':');
                origin.push_str(&port.to_string());
            }
            return Some(origin);
        }
    }
    let fallback_host = normalize_host(trimmed);
    if fallback_host.is_empty() {
        None
    } else {
        Some(format!("https://{fallback_host}"))
    }
}

fn normalize_host(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .or_else(|| trimmed.strip_prefix("wss://"))
        .or_else(|| trimmed.strip_prefix("ws://"))
        .unwrap_or(trimmed);
    without_scheme
        .trim_end_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn resolve_base(runtime_value: &str, env_key: &str, default_host: &str) -> String {
    let selected = if runtime_value.trim().is_empty() {
        env_or_default(env_key, default_host)
    } else {
        runtime_value.trim().to_string()
    };
    normalize_base(&selected).unwrap_or_else(|| format!("https://{default_host}"))
}

fn resolve_cookie_domain(runtime_value: &str) -> String {
    let selected = if runtime_value.trim().is_empty() {
        env_or_default("OPENBLIVE_COOKIE_DOMAIN", DEFAULT_COOKIE_DOMAIN)
    } else {
        runtime_value.trim().to_string()
    };
    let normalized = normalize_host(&selected);
    if normalized.is_empty() {
        return DEFAULT_COOKIE_DOMAIN.to_string();
    }
    if normalized.starts_with('.') {
        return normalized;
    }
    if normalized.eq_ignore_ascii_case("localhost") || normalized.parse::<IpAddr>().is_ok() {
        return normalized;
    }
    format!(".{normalized}")
}

fn resolve_danmu_host(runtime_value: &str) -> String {
    let selected = if runtime_value.trim().is_empty() {
        env_or_default("OPENBLIVE_DANMU_HOST", DEFAULT_DANMU_HOST)
    } else {
        runtime_value.trim().to_string()
    };
    let normalized = normalize_host(&selected);
    if normalized.is_empty() {
        DEFAULT_DANMU_HOST.to_string()
    } else {
        normalized
    }
}

fn resolve_app_key(runtime_value: &str) -> String {
    if !runtime_value.trim().is_empty() {
        return runtime_value.trim().to_string();
    }
    env_or_default("OPENBLIVE_APP_KEY", DEFAULT_APP_KEY)
}

fn resolve_app_sec(runtime_value: &str) -> String {
    if !runtime_value.trim().is_empty() {
        return runtime_value.trim().to_string();
    }
    env_or_default("OPENBLIVE_APP_SEC", DEFAULT_APP_SEC)
}

fn system_platform_user_agent_prefix() -> String {
    let arch = std::env::consts::ARCH;
    if cfg!(target_os = "windows") {
        return match arch {
            "x86_64" => "Windows NT 10.0; Win64; x64".to_string(),
            "aarch64" => "Windows NT 10.0; Win64; ARM64".to_string(),
            _ => format!("Windows NT 10.0; {arch}"),
        };
    }
    if cfg!(target_os = "macos") {
        return match arch {
            "aarch64" => "Macintosh; Apple Silicon; Mac OS X 13_6_7".to_string(),
            "x86_64" => "Macintosh; Intel Mac OS X 10_15_7".to_string(),
            _ => format!("Macintosh; {arch}; Mac OS X 13_6_7"),
        };
    }
    if cfg!(target_os = "linux") {
        return match arch {
            "x86_64" => "X11; Linux x86_64".to_string(),
            "aarch64" => "X11; Linux aarch64".to_string(),
            _ => format!("X11; Linux {arch}"),
        };
    }
    format!("X11; {}", std::env::consts::OS)
}

pub fn generate_system_http_user_agent() -> String {
    format!(
        "Mozilla/5.0 ({}) {}",
        system_platform_user_agent_prefix(),
        DEFAULT_HTTP_UA_SUFFIX
    )
}

fn resolve_http_user_agent(runtime_value: &str) -> String {
    if !runtime_value.trim().is_empty() {
        return runtime_value.trim().to_string();
    }
    std::env::var("OPENBLIVE_HTTP_USER_AGENT")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(generate_system_http_user_agent)
}

fn resolve_livehime_version_override(runtime_value: &str) -> String {
    if !runtime_value.trim().is_empty() {
        return runtime_value.trim().to_string();
    }
    std::env::var("OPENBLIVE_LIVEHIME_VERSION")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
}

fn resolve_livehime_build_override(runtime_value: &str) -> Option<u64> {
    if !runtime_value.trim().is_empty() {
        return runtime_value
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|value| *value > 0);
    }
    std::env::var("OPENBLIVE_LIVEHIME_BUILD")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
}

fn resolve_live_platform(runtime_value: &str) -> String {
    if !runtime_value.trim().is_empty() {
        return runtime_value.trim().to_string();
    }
    env_or_default("OPENBLIVE_LIVE_PLATFORM", DEFAULT_LIVE_PLATFORM)
}

fn with_runtime<T>(selector: impl FnOnce(&RuntimeOverrides) -> T) -> T {
    match runtime_overrides().read() {
        Ok(guard) => selector(&guard),
        Err(_) => selector(&RuntimeOverrides::default()),
    }
}

pub fn set_runtime_overrides_from_config(cfg: &crate::models::PersistConfig) {
    if let Ok(mut guard) = runtime_overrides().write() {
        guard.host_www = cfg.host_www.clone();
        guard.host_api = cfg.host_api.clone();
        guard.host_live_api = cfg.host_live_api.clone();
        guard.host_passport = cfg.host_passport.clone();
        guard.host_live_web = cfg.host_live_web.clone();
        guard.cookie_domain = cfg.cookie_domain.clone();
        guard.danmu_host = cfg.danmu_host.clone();
        guard.danmu_wss_port = cfg.danmu_wss_port;
        guard.app_key = cfg.app_key.clone();
        guard.app_sec = cfg.app_sec.clone();
        guard.http_user_agent = cfg.http_user_agent.clone();
        guard.livehime_version_override = cfg.livehime_version_override.clone();
        guard.livehime_build_override = cfg.livehime_build_override.clone();
        guard.live_platform = cfg.live_platform.clone();
        guard.app_buvid = cfg.app_buvid.clone();
        guard.live_client_version = cfg.live_client_version.clone();
        guard.live_client_build = cfg.live_client_build;
    }
}

pub fn set_live_client_identity(version: &str, build: u64) {
    if let Ok(mut guard) = runtime_overrides().write() {
        if !version.trim().is_empty() {
            guard.live_client_version = version.trim().to_string();
        }
        if build > 0 {
            guard.live_client_build = build;
        }
    }
}

fn base_www() -> String {
    with_runtime(|cfg| resolve_base(&cfg.host_www, "OPENBLIVE_HOST_WWW", DEFAULT_HOST_WWW))
}

fn base_api() -> String {
    with_runtime(|cfg| resolve_base(&cfg.host_api, "OPENBLIVE_HOST_API", DEFAULT_HOST_API))
}

fn base_live_api() -> String {
    with_runtime(|cfg| {
        resolve_base(
            &cfg.host_live_api,
            "OPENBLIVE_HOST_LIVE_API",
            DEFAULT_HOST_LIVE_API,
        )
    })
}

fn base_passport() -> String {
    with_runtime(|cfg| {
        resolve_base(
            &cfg.host_passport,
            "OPENBLIVE_HOST_PASSPORT",
            DEFAULT_HOST_PASSPORT,
        )
    })
}

fn base_live_web() -> String {
    with_runtime(|cfg| {
        resolve_base(
            &cfg.host_live_web,
            "OPENBLIVE_HOST_LIVE_WEB",
            DEFAULT_HOST_LIVE_WEB,
        )
    })
}

pub fn cookie_domain() -> String {
    with_runtime(|cfg| resolve_cookie_domain(&cfg.cookie_domain))
}

pub fn danmu_default_host() -> String {
    with_runtime(|cfg| resolve_danmu_host(&cfg.danmu_host))
}

pub fn app_key() -> String {
    with_runtime(|cfg| resolve_app_key(&cfg.app_key))
}

pub fn app_sec() -> String {
    with_runtime(|cfg| resolve_app_sec(&cfg.app_sec))
}

pub fn http_user_agent() -> String {
    with_runtime(|cfg| resolve_http_user_agent(&cfg.http_user_agent))
}

pub fn livehime_version_override() -> String {
    with_runtime(|cfg| resolve_livehime_version_override(&cfg.livehime_version_override))
}

pub fn livehime_build_override() -> Option<u64> {
    with_runtime(|cfg| resolve_livehime_build_override(&cfg.livehime_build_override))
}

pub fn live_platform() -> String {
    with_runtime(|cfg| resolve_live_platform(&cfg.live_platform))
}

pub fn app_buvid() -> String {
    with_runtime(|cfg| cfg.app_buvid.trim().to_string())
}

pub fn effective_livehime_version_and_build() -> (String, u64) {
    let override_version = livehime_version_override();
    let override_build = livehime_build_override();
    let (runtime_version, runtime_build) = with_runtime(|cfg| {
        (
            cfg.live_client_version.trim().to_string(),
            cfg.live_client_build,
        )
    });

    let version = if !override_version.trim().is_empty() {
        override_version
    } else if !runtime_version.is_empty() {
        runtime_version
    } else {
        DEFAULT_LIVEHIME_VERSION.to_string()
    };

    let build = override_build
        .or_else(|| (runtime_build > 0).then_some(runtime_build))
        .unwrap_or(DEFAULT_LIVEHIME_BUILD);

    (version, build)
}

pub fn livehime_app_user_agent() -> String {
    let (version, build) = effective_livehime_version_and_build();
    format!("LiveHime/{version} os/Windows pc_app/livehime build/{build} osVer/10.0_x86_64")
}

pub fn livehime_web_user_agent() -> String {
    let custom = with_runtime(|cfg| cfg.http_user_agent.trim().to_string());
    if !custom.is_empty() {
        return custom;
    }
    if let Ok(env_ua) = std::env::var("OPENBLIVE_HTTP_USER_AGENT") {
        let trimmed = env_ua.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let (_, build) = effective_livehime_version_and_build();
    format!("{} pc_app/livehime build/{build}", generate_system_http_user_agent())
}

pub fn device_name() -> String {
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let sanitized: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .take(48)
        .collect();
    if sanitized.is_empty() {
        "DESKTOP-LIVE".to_string()
    } else {
        sanitized
    }
}

pub fn is_allowed_login_redirect_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw.trim()) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return false;
    }

    let configured_origins = [base_passport(), base_www(), base_api(), base_live_web()];
    for origin in configured_origins {
        if let Ok(base) = Url::parse(&origin) {
            if base.scheme() == url.scheme()
                && base.host_str() == url.host_str()
                && base.port_or_known_default() == url.port_or_known_default()
            {
                return true;
            }
        }
    }

    if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
        return false;
    }

    matches!(
        url.host_str(),
        Some("passport.bilibili.com") | Some("passport.biligame.com")
    )
}

pub fn danmu_default_wss_port() -> u64 {
    let runtime_port = with_runtime(|cfg| cfg.danmu_wss_port);
    if (1..=65535).contains(&runtime_port) {
        return runtime_port;
    }
    std::env::var("OPENBLIVE_DANMU_WSS_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| (1..=65535).contains(value))
        .unwrap_or(DEFAULT_DANMU_WSS_PORT)
}

pub fn www(path: &str) -> String {
    format!("{}{}", base_www(), path)
}

pub fn api(path: &str) -> String {
    format!("{}{}", base_api(), path)
}

pub fn live_api(path: &str) -> String {
    format!("{}{}", base_live_api(), path)
}

pub fn passport(path: &str) -> String {
    format!("{}{}", base_passport(), path)
}

pub fn live_web(path: &str) -> String {
    format!("{}{}", base_live_web(), path)
}

pub fn danmu_wss(host: &str, port: u64) -> String {
    format!("wss://{}:{}/sub", host, port)
}

pub fn api_origin() -> String {
    api("/")
}

pub fn live_web_origin() -> String {
    live_web("")
}

pub fn www_origin() -> String {
    www("/")
}

#[cfg(test)]
mod tests {
    use super::{
        is_allowed_login_redirect_url, livehime_app_user_agent, livehime_web_user_agent,
    };

    #[test]
    fn generates_livehime_user_agents() {
        let app_ua = livehime_app_user_agent();
        assert!(app_ua.starts_with("LiveHime/"));
        assert!(app_ua.contains("pc_app/livehime build/"));

        let web_ua = livehime_web_user_agent();
        assert!(web_ua.contains("Mozilla/5.0"));
        assert!(web_ua.contains("pc_app/livehime build/"));
    }

    #[test]
    fn validates_login_redirect_urls() {
        assert!(is_allowed_login_redirect_url(
            "https://passport.bilibili.com/x/passport-login/web/login?token=abc"
        ));
        assert!(is_allowed_login_redirect_url(
            "https://passport.biligame.com/x/passport-login/web/login"
        ));
        assert!(!is_allowed_login_redirect_url(
            "http://passport.bilibili.com/x/passport-login/web/login"
        ));
        assert!(!is_allowed_login_redirect_url(
            "https://evil.example.com/steal"
        ));
        assert!(!is_allowed_login_redirect_url(
            "https://user:pass@passport.bilibili.com/login"
        ));
        assert!(!is_allowed_login_redirect_url(
            "https://passport.bilibili.com/login#frag"
        ));
    }
}
