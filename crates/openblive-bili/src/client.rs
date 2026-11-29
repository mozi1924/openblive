use openblive_core::constants::DEFAULT_DEVICE_PLATFORM;
use openblive_core::endpoints;
use anyhow::Result;
use reqwest::cookie::{CookieStore, Jar};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, COOKIE, ORIGIN, REFERER, USER_AGENT};
use reqwest::multipart::Form;
use std::collections::BTreeMap;
use std::sync::Arc;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestProfile {
    Web,
    App,
}

#[derive(Clone)]
pub struct BiliClient {
    pub http: reqwest::Client,
    pub jar: Arc<Jar>,
}

impl BiliClient {
    pub fn new() -> Self {
        let jar = Arc::new(Jar::default());
        let ua = endpoints::http_user_agent();
        let http = reqwest::Client::builder()
            .cookie_provider(jar.clone())
            .user_agent(ua)
            .build()
            .unwrap();

        Self { http, jar }
    }

    pub fn with_cookie(cookie_header: &str) -> Self {
        let client = Self::new();
        if !cookie_header.trim().is_empty() {
            client.apply_cookie_header(cookie_header);
        }
        client
    }

    pub async fn get_json(
        &self,
        url: &str,
        params: &[(&str, String)],
    ) -> Result<serde_json::Value> {
        self.get_json_with_profile(url, params, "", RequestProfile::Web)
            .await
    }

    pub async fn get_json_with_cookie(
        &self,
        url: &str,
        params: &[(&str, String)],
        cookie_header: &str,
    ) -> Result<serde_json::Value> {
        self.get_json_with_profile(url, params, cookie_header, RequestProfile::Web)
            .await
    }

    pub async fn get_json_with_profile(
        &self,
        url: &str,
        params: &[(&str, String)],
        cookie_header: &str,
        profile: RequestProfile,
    ) -> Result<serde_json::Value> {
        let mut request = self.http.get(url).query(params);
        request = apply_profile_headers(request, profile);
        let trimmed = cookie_header.trim();
        if !trimmed.is_empty() {
            let enriched = enrich_device_cookies(trimmed);
            request = request.header(COOKIE, enriched);
        }
        Ok(request.send().await?.json().await?)
    }

    pub async fn post_form(
        &self,
        url: &str,
        form: &BTreeMap<String, String>,
    ) -> Result<serde_json::Value> {
        self.post_form_with_profile(url, form, "", RequestProfile::Web)
            .await
    }

    pub async fn post_form_with_cookie(
        &self,
        url: &str,
        form: &BTreeMap<String, String>,
        cookie_header: &str,
    ) -> Result<serde_json::Value> {
        self.post_form_with_profile(url, form, cookie_header, RequestProfile::Web)
            .await
    }

    pub async fn post_form_with_profile(
        &self,
        url: &str,
        form: &BTreeMap<String, String>,
        cookie_header: &str,
        profile: RequestProfile,
    ) -> Result<serde_json::Value> {
        let mut request = self.http.post(url).form(form);
        request = apply_profile_headers(request, profile);
        let trimmed = cookie_header.trim();
        if !trimmed.is_empty() {
            let enriched = enrich_device_cookies(trimmed);
            request = request.header(COOKIE, enriched);
        }
        Ok(request.send().await?.json().await?)
    }

    pub async fn post_query_with_profile(
        &self,
        url: &str,
        params: &[(&str, String)],
        cookie_header: &str,
        profile: RequestProfile,
    ) -> Result<serde_json::Value> {
        let mut request = self.http.post(url).query(params);
        request = apply_profile_headers(request, profile);
        let trimmed = cookie_header.trim();
        if !trimmed.is_empty() {
            let enriched = enrich_device_cookies(trimmed);
            request = request.header(COOKIE, enriched);
        }
        Ok(request.send().await?.json().await?)
    }

    pub async fn post_multipart_with_cookie(
        &self,
        url: &str,
        form: Form,
        cookie_header: &str,
    ) -> Result<serde_json::Value> {
        let mut request = self.http.post(url).multipart(form);
        request = apply_profile_headers(request, RequestProfile::Web);
        let trimmed = cookie_header.trim();
        if !trimmed.is_empty() {
            let enriched = enrich_device_cookies(trimmed);
            request = request.header(COOKIE, enriched);
        }
        Ok(request.send().await?.json().await?)
    }

    pub fn cookie_header_for(&self, url: &str) -> String {
        self.jar
            .cookies(&Url::parse(url).unwrap())
            .and_then(|value| value.to_str().ok().map(|raw| raw.to_string()))
            .unwrap_or_default()
    }

    pub fn apply_cookie_header(&self, cookie_header: &str) {
        let url = Url::parse(&endpoints::www_origin()).unwrap();
        let cookie_domain = endpoints::cookie_domain();
        for kv in cookie_header
            .split(';')
            .map(|item| item.trim())
            .filter(|item| !item.is_empty())
        {
            let enriched = format!("{kv}; Domain={}; Path=/; Secure; HttpOnly", cookie_domain);
            self.jar.add_cookie_str(&enriched, &url);
        }
    }
}

pub fn apply_profile_headers(
    mut request: reqwest::RequestBuilder,
    profile: RequestProfile,
) -> reqwest::RequestBuilder {
    let buvid = endpoints::app_buvid();
    if !buvid.is_empty() {
        request = request.header("buvid", buvid);
    }

    match profile {
        RequestProfile::App => request.header(USER_AGENT, endpoints::livehime_app_user_agent()),
        RequestProfile::Web => {
            let live_origin = endpoints::live_web_origin();
            let origin = live_origin.trim_end_matches('/').to_string();
            let referer = format!("{origin}/");
            request
                .header(USER_AGENT, endpoints::livehime_web_user_agent())
                .header(ACCEPT, "*/*")
                .header(ACCEPT_LANGUAGE, "zh-CN,zh;q=0.9")
                .header(ORIGIN, origin)
                .header(REFERER, referer)
                .header("sec-ch-ua-mobile", "?0")
                .header("Sec-Fetch-Site", "same-site")
                .header("Sec-Fetch-Mode", "cors")
                .header("Sec-Fetch-Dest", "empty")
        }
    }
}

pub fn enrich_device_cookies(cookie_header: &str) -> String {
    let mut updated = cookie_header.trim().to_string();
    if parse_cookie_value(&updated, "appkey").is_none() {
        updated = upsert_cookie_value(&updated, "appkey", &endpoints::app_key());
    }
    if parse_cookie_value(&updated, "device_name").is_none() {
        updated = upsert_cookie_value(&updated, "device_name", &endpoints::device_name());
    }
    if parse_cookie_value(&updated, "device_platform").is_none() {
        updated = upsert_cookie_value(&updated, "device_platform", DEFAULT_DEVICE_PLATFORM);
    }
    let buvid = endpoints::app_buvid();
    if !buvid.is_empty() && parse_cookie_value(&updated, "buvid3").is_none() {
        updated = upsert_cookie_value(&updated, "buvid3", &buvid);
    }
    updated
}

pub fn parse_cookie_value(cookie_header: &str, key: &str) -> Option<String> {
    cookie_header
        .split(';')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .rev()
        .find_map(|kv| {
            let mut parts = kv.splitn(2, '=');
            let k = parts.next()?.trim();
            if k == key {
                Some(parts.next().unwrap_or("").trim().to_string())
            } else {
                None
            }
        })
}

pub fn upsert_cookie_value(cookie_header: &str, key: &str, value: &str) -> String {
    let mut items: Vec<(String, String)> = cookie_header
        .split(';')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .filter_map(|kv| {
            let mut parts = kv.splitn(2, '=');
            let k = parts.next()?.trim().to_string();
            let v = parts.next().unwrap_or("").trim().to_string();
            Some((k, v))
        })
        .collect();

    let mut found = false;
    for (k, v) in &mut items {
        if k == key {
            *v = value.to_string();
            found = true;
            break;
        }
    }
    if !found {
        items.push((key.to_string(), value.to_string()));
    }

    items
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::{parse_cookie_value, upsert_cookie_value};

    #[test]
    fn test_parse_cookie_value() {
        let cookie = "SESSDATA=abc%3D123; bili_jct=xyz; DedeUserID=100; enc=base64==data==";
        assert_eq!(parse_cookie_value(cookie, "SESSDATA"), Some("abc%3D123".to_string()));
        assert_eq!(parse_cookie_value(cookie, "bili_jct"), Some("xyz".to_string()));
        assert_eq!(parse_cookie_value(cookie, "DedeUserID"), Some("100".to_string()));
        assert_eq!(parse_cookie_value(cookie, "enc"), Some("base64==data==".to_string()));
        assert_eq!(parse_cookie_value(cookie, "missing"), None);
    }

    #[test]
    fn test_upsert_cookie_value() {
        let cookie = "SESSDATA=abc; bili_jct=xyz";
        let updated = upsert_cookie_value(cookie, "bili_jct", "new_csrf");
        assert_eq!(updated, "SESSDATA=abc; bili_jct=new_csrf");

        let added = upsert_cookie_value(&updated, "buvid3", "b3_val");
        assert_eq!(added, "SESSDATA=abc; bili_jct=new_csrf; buvid3=b3_val");

        let base64_val = upsert_cookie_value(cookie, "token", "abc=123==456");
        assert_eq!(parse_cookie_value(&base64_val, "token"), Some("abc=123==456".to_string()));
    }

    #[test]
    fn test_enrich_device_cookies_adds_missing_fields_without_overwriting() {
        let enriched = super::enrich_device_cookies("SESSDATA=abc; appkey=custom_key");
        assert_eq!(
            parse_cookie_value(&enriched, "appkey"),
            Some("custom_key".to_string())
        );
        assert!(parse_cookie_value(&enriched, "device_name").is_some());
        assert_eq!(
            parse_cookie_value(&enriched, "device_platform"),
            Some("Windows Version: 10.0 x86_64".to_string())
        );
    }
}



