use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

#[derive(Clone, Serialize)]
pub(crate) struct StreamEndpoint {
    pub(crate) protocol: String,
    pub(crate) addr: String,
    pub(crate) code: String,
    pub(crate) full_url: String,
}

fn parse_protocol_from_addr(addr: &str) -> String {
    if let Some((scheme, _)) = addr.split_once("://") {
        return scheme.trim().to_ascii_lowercase();
    }
    String::new()
}

pub(crate) fn join_stream_url(protocol: &str, addr: &str, code: &str) -> String {
    if code.is_empty() {
        return addr.to_string();
    }
    if addr.is_empty() {
        return code.to_string();
    }
    if is_srt_protocol(protocol) {
        if addr.ends_with('?')
            || addr.ends_with('&')
            || code.starts_with('?')
            || code.starts_with('&')
            || code.starts_with('/')
        {
            format!("{addr}{code}")
        } else if addr.contains('?') {
            format!("{addr}&{code}")
        } else {
            format!("{addr}?{code}")
        }
    } else {
        format!("{addr}{code}")
    }
}

fn parse_stream_endpoint(value: &Value, fallback_protocol: &str) -> Option<StreamEndpoint> {
    let addr = value["addr"].as_str().unwrap_or("").trim().to_string();
    let code = value["code"].as_str().unwrap_or("").trim().to_string();
    if addr.is_empty() && code.is_empty() {
        return None;
    }

    let mut protocol = value["protocol"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if protocol.is_empty() {
        protocol = parse_protocol_from_addr(&addr);
    }
    if protocol.is_empty() {
        protocol = fallback_protocol.to_ascii_lowercase();
    }

    let full_url = join_stream_url(&protocol, &addr, &code);
    Some(StreamEndpoint {
        protocol,
        full_url,
        addr,
        code,
    })
}

pub(crate) fn collect_stream_endpoints(data: &Value) -> Vec<StreamEndpoint> {
    let mut endpoints: Vec<StreamEndpoint> = Vec::new();
    if let Some(primary) = parse_stream_endpoint(&data["rtmp"], "rtmp") {
        endpoints.push(primary);
    }
    if let Some(protocols) = data["protocols"].as_array() {
        for protocol in protocols {
            if let Some(endpoint) = parse_stream_endpoint(protocol, "rtmp") {
                endpoints.push(endpoint);
            }
        }
    }

    let mut dedup = HashSet::new();
    endpoints
        .into_iter()
        .filter(|item| {
            let key = format!("{}|{}|{}", item.protocol, item.addr, item.code);
            dedup.insert(key)
        })
        .collect()
}

pub(crate) fn is_srt_protocol(protocol: &str) -> bool {
    protocol.eq_ignore_ascii_case("srt") || protocol.eq_ignore_ascii_case("rtmpsrt")
}

fn mask_endpoint_origin(addr: &str) -> String {
    let trimmed = addr.trim();
    if let Ok(parsed) = url::Url::parse(trimmed) {
        if let Some(host) = parsed.host_str() {
            return match parsed.port() {
                Some(port) => format!("{}://{}:{}", parsed.scheme(), host, port),
                None => format!("{}://{}", parsed.scheme(), host),
            };
        }
    }
    if let Some((scheme, _)) = trimmed.split_once("://") {
        let scheme = scheme.trim();
        if !scheme.is_empty() {
            return format!("{scheme}://...");
        }
    }
    "<invalid>".to_string()
}

pub(crate) fn summarize_endpoints_masked(endpoints: &[StreamEndpoint]) -> String {
    endpoints
        .iter()
        .map(|ep| format!("{}({})", ep.protocol, mask_endpoint_origin(&ep.addr)))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn is_obs_compatible_srt_endpoint(ep: &StreamEndpoint) -> bool {
    is_srt_protocol(&ep.protocol)
        && !ep.addr.trim().to_ascii_lowercase().starts_with("rtmpsrt://")
        && !ep.full_url.trim().to_ascii_lowercase().starts_with("rtmpsrt://")
}

#[cfg(test)]
pub(crate) fn select_primary_endpoint(
    endpoints: &[StreamEndpoint],
    prefer_protocol: &str,
) -> (Option<StreamEndpoint>, bool) {
    select_primary_endpoint_for_mode(endpoints, prefer_protocol, "none")
}

pub(crate) fn select_primary_endpoint_for_mode(
    endpoints: &[StreamEndpoint],
    prefer_protocol: &str,
    live_control_mode: &str,
) -> (Option<StreamEndpoint>, bool) {
    if endpoints.is_empty() {
        return (None, false);
    }

    let normalized = prefer_protocol.trim().to_ascii_lowercase();
    let is_obs_ws = live_control_mode.trim().eq_ignore_ascii_case("obs_ws");
    match normalized.as_str() {
        "srt_only" => {
            let srt = endpoints
                .iter()
                .find(|item| is_srt_protocol(&item.protocol))
                .cloned();
            (srt, false)
        }
        "srt_fallback_rtmp" => {
            let srt_candidate = if is_obs_ws {
                endpoints
                    .iter()
                    .find(|item| is_obs_compatible_srt_endpoint(item))
            } else {
                endpoints
                    .iter()
                    .find(|item| is_srt_protocol(&item.protocol))
            };
            if let Some(srt) = srt_candidate {
                return (Some(srt.clone()), false);
            }
            let fallback = endpoints
                .iter()
                .find(|item| item.protocol == "rtmp")
                .cloned()
                .or_else(|| endpoints.first().cloned());
            (fallback, true)
        }
        _ => {
            let rtmp = endpoints
                .iter()
                .find(|item| item.protocol == "rtmp")
                .cloned()
                .or_else(|| endpoints.first().cloned());
            (rtmp, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        collect_stream_endpoints, join_stream_url, select_primary_endpoint,
        select_primary_endpoint_for_mode, summarize_endpoints_masked, StreamEndpoint,
    };
    use serde_json::json;

    fn ep(protocol: &str, addr: &str) -> StreamEndpoint {
        StreamEndpoint {
            protocol: protocol.to_string(),
            addr: addr.to_string(),
            code: "key".to_string(),
            full_url: format!("{addr}key"),
        }
    }

    #[test]
    fn selects_endpoint_by_preference() {
        let with_srt = vec![
            ep("rtmp", "rtmp://tx.example.com/"),
            ep("srt", "rtmpsrt://srt.example.com/"),
        ];
        let rtmp_only = vec![ep("rtmp", "rtmp://tx.example.com/")];

        let (sel, fb) = select_primary_endpoint(&with_srt, "rtmp");
        assert_eq!(sel.unwrap().protocol, "rtmp");
        assert!(!fb);

        let (sel, fb) = select_primary_endpoint(&with_srt, "srt_fallback_rtmp");
        assert_eq!(sel.unwrap().protocol, "srt");
        assert!(!fb);

        let (sel, fb) = select_primary_endpoint(&rtmp_only, "srt_fallback_rtmp");
        assert_eq!(sel.unwrap().protocol, "rtmp");
        assert!(fb);

        let (sel, fb) = select_primary_endpoint(&with_srt, "srt_only");
        assert_eq!(sel.unwrap().protocol, "srt");
        assert!(!fb);

        let (sel, fb) = select_primary_endpoint(&rtmp_only, "srt_only");
        assert!(sel.is_none());
        assert!(!fb);
    }

    #[test]
    fn collects_and_deduplicates_rtmp_and_srt_endpoints() {
        let data = json!({
            "rtmp": {
                "addr": "rtmp://tx.example.com/live-bvc/",
                "code": "?streamname=live_1&key=secret1"
            },
            "protocols": [
                {
                    "protocol": "rtmp",
                    "addr": "rtmp://tx.example.com/live-bvc/",
                    "code": "?streamname=live_1&key=secret1"
                },
                {
                    "protocol": "rtmp",
                    "addr": "rtmp://backup.example.com/live-bvc/",
                    "code": "?streamname=live_1&key=secret2"
                },
                {
                    "protocol": "srt",
                    "addr": "srt://srt1.example.com:6000?streamid=#!::r=live_1",
                    "code": "srt_secret_code"
                },
                {
                    "protocol": "rtmpsrt",
                    "addr": "rtmpsrt://srt2.example.com:7000/live-bvc/",
                    "code": "?key=secret3"
                },
                {
                    "protocol": "srt",
                    "addr": "",
                    "code": ""
                }
            ]
        });

        let endpoints = collect_stream_endpoints(&data);
        assert_eq!(endpoints.len(), 4);
        assert_eq!(endpoints[0].protocol, "rtmp");
        assert_eq!(endpoints[0].addr, "rtmp://tx.example.com/live-bvc/");
        assert_eq!(endpoints[1].protocol, "rtmp");
        assert_eq!(endpoints[1].addr, "rtmp://backup.example.com/live-bvc/");
        assert_eq!(endpoints[2].protocol, "srt");
        assert_eq!(
            endpoints[2].addr,
            "srt://srt1.example.com:6000?streamid=#!::r=live_1"
        );
        assert_eq!(endpoints[3].protocol, "rtmpsrt");
        assert_eq!(
            endpoints[3].addr,
            "rtmpsrt://srt2.example.com:7000/live-bvc/"
        );
    }

    #[test]
    fn summarize_endpoints_masked_hides_paths_queries_and_codes() {
        let endpoints = vec![
            StreamEndpoint {
                protocol: "rtmp".to_string(),
                addr: "rtmp://tx.example.com/live-bvc/?secret=1".to_string(),
                code: "?key=super_secret_key".to_string(),
                full_url: "rtmp://tx.example.com/live-bvc/?secret=1?key=super_secret_key"
                    .to_string(),
            },
            StreamEndpoint {
                protocol: "srt".to_string(),
                addr: "srt://srt.example.com:6000?streamid=secret_stream".to_string(),
                code: "top_secret_code".to_string(),
                full_url: "srt://srt.example.com:6000?streamid=secret_streamtop_secret_code"
                    .to_string(),
            },
            StreamEndpoint {
                protocol: "rtmpsrt".to_string(),
                addr: "rtmpsrt://not a valid url/secret".to_string(),
                code: "code123".to_string(),
                full_url: String::new(),
            },
            StreamEndpoint {
                protocol: "srt".to_string(),
                addr: "invalid-no-scheme/secret".to_string(),
                code: "code456".to_string(),
                full_url: String::new(),
            },
        ];

        let summary = summarize_endpoints_masked(&endpoints);
        assert_eq!(
            summary,
            "rtmp(rtmp://tx.example.com), srt(srt://srt.example.com:6000), rtmpsrt(rtmpsrt://...), srt(<invalid>)"
        );
        assert!(!summary.contains("live-bvc"));
        assert!(!summary.contains("secret"));
        assert!(!summary.contains("code123"));
        assert!(!summary.contains("code456"));
    }

    #[test]
    fn join_stream_url_handles_rtmp_and_srt_separators() {
        assert_eq!(
            join_stream_url("rtmp", "rtmp://tx.example.com/live/", "?streamname=live_1&key=abc"),
            "rtmp://tx.example.com/live/?streamname=live_1&key=abc"
        );
        assert_eq!(
            join_stream_url("srt", "srt://srt.example.com:6000", "?streamid=#!::r=live_1"),
            "srt://srt.example.com:6000?streamid=#!::r=live_1"
        );
        assert_eq!(
            join_stream_url("srt", "srt://srt.example.com:6000", "streamid=#!::r=live_1"),
            "srt://srt.example.com:6000?streamid=#!::r=live_1"
        );
        assert_eq!(
            join_stream_url("srt", "srt://srt.example.com:6000?mode=live", "streamid=#!::r=live_1"),
            "srt://srt.example.com:6000?mode=live&streamid=#!::r=live_1"
        );
        assert_eq!(
            join_stream_url("srt", "srt://srt.example.com:6000?streamid=abc", ""),
            "srt://srt.example.com:6000?streamid=abc"
        );
    }

    #[test]
    fn select_primary_endpoint_for_mode_falls_back_to_rtmp_for_obs_ws_when_only_rtmpsrt_exists() {
        let with_rtmpsrt_only = vec![
            ep("rtmp", "rtmp://tx.example.com/"),
            ep("srt", "rtmpsrt://srt.example.com/"),
        ];
        let with_std_srt = vec![
            ep("rtmp", "rtmp://tx.example.com/"),
            ep("srt", "srt://srt.example.com:6000"),
        ];

        let (sel, fb) =
            select_primary_endpoint_for_mode(&with_rtmpsrt_only, "srt_fallback_rtmp", "obs_ws");
        assert_eq!(sel.unwrap().protocol, "rtmp");
        assert!(fb);

        let (sel, fb) =
            select_primary_endpoint_for_mode(&with_std_srt, "srt_fallback_rtmp", "obs_ws");
        assert_eq!(sel.unwrap().protocol, "srt");
        assert!(!fb);

        let (sel, fb) =
            select_primary_endpoint_for_mode(&with_rtmpsrt_only, "srt_fallback_rtmp", "command");
        assert_eq!(sel.unwrap().protocol, "srt");
        assert!(!fb);
    }
}
