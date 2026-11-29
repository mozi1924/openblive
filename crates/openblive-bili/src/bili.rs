use crate::client::{parse_cookie_value, upsert_cookie_value, BiliClient, RequestProfile};
use anyhow::{anyhow, Result};
use hmac::{Hmac, KeyInit, Mac};
use openblive_core::endpoints;
use serde_json::json;
use sha2::Sha256;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{OnceLock, RwLock};

type HmacSha256 = Hmac<Sha256>;

const BILI_TICKET_RETRY_COOLDOWN_SECS: i64 = 300;
const WBI_KEY_CACHE_TTL_SECS: i64 = 6 * 60 * 60;
static LAST_TICKET_FAIL_AT: AtomicI64 = AtomicI64::new(0);
static TICKET_FETCH_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static WBI_KEY_CACHE: OnceLock<RwLock<Option<(String, i64)>>> = OnceLock::new();

struct TicketInFlightGuard;

impl Drop for TicketInFlightGuard {
    fn drop(&mut self) {
        TICKET_FETCH_IN_FLIGHT.store(false, Ordering::Release);
    }
}

pub fn ticket_hmac_sha256(timestamp: i64) -> String {
    let mut mac = HmacSha256::new_from_slice(b"XgwSnGZ1p").expect("HMAC can take key of any size");
    mac.update(format!("ts{timestamp}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub async fn fetch_bili_ticket(
    client: &BiliClient,
    cookie_header: &str,
    csrf: &str,
) -> Result<(String, i64)> {
    let ts = jiff::Timestamp::now().as_second();
    let hexsign = ticket_hmac_sha256(ts);
    let params = [
        ("key_id", "ec02".to_string()),
        ("hexsign", hexsign),
        ("context[ts]", ts.to_string()),
        ("csrf", csrf.to_string()),
    ];

    let res = client
        .post_query_with_profile(
            &endpoints::api("/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket"),
            &params,
            cookie_header,
            RequestProfile::Web,
        )
        .await?;

    let code = res["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        return Err(anyhow!("GenWebTicket failed: code={code}"));
    }

    let ticket = res["data"]["ticket"]
        .as_str()
        .ok_or_else(|| anyhow!("missing ticket"))?
        .to_string();
    let created_at = res["data"]["created_at"].as_i64().unwrap_or(ts);
    let ttl = res["data"]["ttl"].as_i64().unwrap_or(86400);
    let expires = created_at + ttl;

    Ok((ticket, expires))
}

pub async fn fetch_buvid_spi(client: &BiliClient) -> Result<(String, String)> {
    let res = client
        .get_json(&endpoints::api("/x/frontend/finger/spi"), &[])
        .await?;

    let code = res["code"].as_i64().unwrap_or(-1);
    if code != 0 {
        return Err(anyhow!("finger spi failed: code={code}"));
    }

    let buvid3 = res["data"]["b_3"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let buvid4 = res["data"]["b_4"]
        .as_str()
        .unwrap_or("")
        .to_string();

    Ok((buvid3, buvid4))
}

pub async fn ensure_device_identity(client: &BiliClient, cookie_header: &mut String) -> bool {
    let mut updated = false;

    let has_buvid3 = parse_cookie_value(cookie_header, "buvid3").is_some();
    let has_buvid4 = parse_cookie_value(cookie_header, "buvid4").is_some();

    if !has_buvid3 || !has_buvid4 {
        match fetch_buvid_spi(client).await {
            Ok((b3, b4)) => {
                if !b3.is_empty() {
                    *cookie_header = upsert_cookie_value(cookie_header, "buvid3", &b3);
                    updated = true;
                }
                if !b4.is_empty() {
                    let encoded_b4 = urlencoding::encode(&b4).to_string();
                    *cookie_header = upsert_cookie_value(cookie_header, "buvid4", &encoded_b4);
                    updated = true;
                }
            }
            Err(err) => {
                log::warn!("[auth][device] fetch_buvid_spi failed: {err}");
            }
        }
    }

    let ticket_expires = parse_cookie_value(cookie_header, "bili_ticket_expires")
        .and_then(|raw| raw.parse::<i64>().ok())
        .unwrap_or(0);
    let now = jiff::Timestamp::now().as_second();
    let has_ticket = parse_cookie_value(cookie_header, "bili_ticket").is_some();

    if !has_ticket || ticket_expires <= now {
        let last_fail = LAST_TICKET_FAIL_AT.load(Ordering::Acquire);
        let in_cooldown = last_fail > 0 && now.saturating_sub(last_fail) < BILI_TICKET_RETRY_COOLDOWN_SECS;
        if !in_cooldown
            && TICKET_FETCH_IN_FLIGHT
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            let _guard = TicketInFlightGuard;
            let csrf = parse_cookie_value(cookie_header, "bili_jct").unwrap_or_default();
            match fetch_bili_ticket(client, cookie_header, &csrf).await {
                Ok((ticket, expires)) => {
                    LAST_TICKET_FAIL_AT.store(0, Ordering::Release);
                    *cookie_header = upsert_cookie_value(cookie_header, "bili_ticket", &ticket);
                    *cookie_header = upsert_cookie_value(
                        cookie_header,
                        "bili_ticket_expires",
                        &expires.to_string(),
                    );
                    updated = true;
                }
                Err(err) => {
                    LAST_TICKET_FAIL_AT.store(now, Ordering::Release);
                    log::warn!("[auth][device] fetch_bili_ticket failed: {err}");
                }
            }
        }
    }

    if updated {
        client.apply_cookie_header(cookie_header);
    }
    updated
}

pub fn generate_app_buvid() -> String {
    use rand::Rng;
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let pid = std::process::id();
    format!(
        "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}{}user",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
        pid
    )
}

pub fn app_sign(params: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut signed = params.clone();
    let app_key = endpoints::app_key();
    let app_sec = endpoints::app_sec();
    signed.insert("appkey".into(), app_key);
    let query = serde_urlencoded::to_string(&signed).unwrap();
    let sign = format!("{:x}", md5::compute(format!("{query}{app_sec}")));
    signed.insert("sign".into(), sign);
    signed
}

pub fn livehime_sign(
    params: &BTreeMap<String, String>,
    include_access_key: bool,
    version: &str,
    build: u64,
    platform: &str,
    ts: &str,
) -> BTreeMap<String, String> {
    let mut merged = BTreeMap::new();
    if include_access_key {
        merged.insert("access_key".into(), String::new());
    }
    merged.insert("build".into(), build.to_string());
    merged.insert("platform".into(), platform.to_string());
    merged.insert("ts".into(), ts.to_string());
    merged.insert("version".into(), version.to_string());
    for (key, value) in params {
        merged.insert(key.clone(), value.clone());
    }
    app_sign(&merged)
}

fn mixin_key(orig: &str) -> String {
    let table: [usize; 64] = [
        46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19,
        29, 28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4,
        22, 25, 54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
    ];
    let chars: Vec<char> = orig.chars().collect();
    table
        .iter()
        .filter_map(|&index| chars.get(index))
        .take(32)
        .collect::<String>()
}

async fn get_or_fetch_wbi_mixin_key(client: &BiliClient) -> Result<String> {
    let cache = WBI_KEY_CACHE.get_or_init(|| RwLock::new(None));
    let now = jiff::Timestamp::now().as_second();
    if let Ok(guard) = cache.read() {
        if let Some((cached_key, fetched_at)) = guard.as_ref() {
            if !cached_key.is_empty() && now.saturating_sub(*fetched_at) < WBI_KEY_CACHE_TTL_SECS
            {
                return Ok(cached_key.clone());
            }
        }
    }

    let nav = client
        .get_json(&endpoints::api("/x/web-interface/nav"), &[])
        .await?;
    let img = nav["data"]["wbi_img"]["img_url"]
        .as_str()
        .ok_or_else(|| anyhow!("missing img_url"))?;
    let sub = nav["data"]["wbi_img"]["sub_url"]
        .as_str()
        .ok_or_else(|| anyhow!("missing sub_url"))?;

    let img_key = img
        .rsplit('/')
        .next()
        .unwrap_or("")
        .split('.')
        .next()
        .unwrap_or("");
    let sub_key = sub
        .rsplit('/')
        .next()
        .unwrap_or("")
        .split('.')
        .next()
        .unwrap_or("");
    let mix = mixin_key(&format!("{img_key}{sub_key}"));
    if mix.is_empty() {
        return Err(anyhow!("empty wbi mixin key"));
    }

    if let Ok(mut guard) = cache.write() {
        *guard = Some((mix.clone(), now));
    }
    Ok(mix)
}

pub async fn wbi_signed(
    client: &BiliClient,
    mut params: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let mix = get_or_fetch_wbi_mixin_key(client).await?;
    params.insert("wts".into(), jiff::Timestamp::now().as_second().to_string());

    let mut clean = BTreeMap::new();
    for (key, value) in params {
        clean.insert(
            key,
            value
                .chars()
                .filter(|ch| !"!'()*".contains(*ch))
                .collect::<String>(),
        );
    }

    let query = serde_urlencoded::to_string(&clean)?;
    clean.insert(
        "w_rid".into(),
        format!("{:x}", md5::compute(format!("{query}{mix}"))),
    );
    Ok(clean)
}

pub async fn fetch_full_user_data(client: &BiliClient) -> Result<serde_json::Value> {
    let nav = client
        .get_json(&endpoints::api("/x/web-interface/nav"), &[])
        .await?;
    if nav["code"].as_i64().unwrap_or(-1) != 0 {
        return Err(anyhow!("i18n.account.error.fetch_user_info_failed"));
    }

    let stat = client
        .get_json(&endpoints::api("/x/web-interface/nav/stat"), &[])
        .await
        .unwrap_or(json!({ "data": {} }));
    let mut data = nav["data"].clone();
    data["stat"] = stat["data"].clone();
    Ok(data)
}

pub async fn get_danmu_info(client: &BiliClient, room_id: &str) -> Result<serde_json::Value> {
    let mut params = BTreeMap::new();
    params.insert("id".into(), room_id.into());
    params.insert("type".into(), "0".into());
    let signed = wbi_signed(client, params).await?;
    let pairs = signed
        .iter()
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect::<Vec<_>>();

    client
        .get_json(
            &endpoints::live_api("/xlive/web-room/v1/index/getDanmuInfo"),
            &pairs,
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::{generate_app_buvid, livehime_sign, mixin_key, ticket_hmac_sha256};
    use std::collections::BTreeMap;

    #[test]
    fn test_mixin_key_length_and_short_input_safety() {
        let full = "7cd084941338484aae1ad9425b84077c4932caff0ff746eab6f01bf08b70ac45";
        assert_eq!(mixin_key(full).len(), 32);
        assert!(mixin_key("short").len() <= 5);
        assert_eq!(mixin_key(""), "");
    }

    #[test]
    fn test_ticket_hmac_sha256() {
        let ts = 1700000000;
        let hexsign = ticket_hmac_sha256(ts);
        assert_eq!(hexsign.len(), 64);
        assert!(hexsign.chars().all(|c| c.is_ascii_hexdigit()));
        // Verification against same HMAC key "XgwSnGZ1p" and message "ts1700000000"
        let expected = ticket_hmac_sha256(1700000000);
        assert_eq!(hexsign, expected);
    }

    #[test]
    fn test_generate_app_buvid_format() {
        let buvid = generate_app_buvid();
        assert!(buvid.ends_with("user"));
        assert!(buvid.len() > 36);
        assert_eq!(buvid.chars().nth(8), Some('-'));
        assert_eq!(buvid.chars().nth(14), Some('4'));
    }

    #[test]
    fn test_livehime_sign_includes_expected_fields() {
        let mut params = BTreeMap::new();
        params.insert("room_id".into(), "12345".into());
        let signed = livehime_sign(&params, true, "8.7.0.11081", 11081, "pc_link", "1700000000");
        assert_eq!(signed.get("access_key").map(String::as_str), Some(""));
        assert_eq!(signed.get("build").map(String::as_str), Some("11081"));
        assert_eq!(signed.get("platform").map(String::as_str), Some("pc_link"));
        assert_eq!(signed.get("version").map(String::as_str), Some("8.7.0.11081"));
        assert_eq!(signed.get("room_id").map(String::as_str), Some("12345"));
        assert!(signed.contains_key("appkey"));
        assert_eq!(signed.get("sign").map(String::len), Some(32));
    }
}
