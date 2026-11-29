use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_live_client_version() -> String {
    crate::constants::DEFAULT_LIVEHIME_VERSION.to_string()
}

fn default_live_client_build() -> u64 {
    crate::constants::DEFAULT_LIVEHIME_BUILD
}

fn default_live_client_synced_at() -> i64 {
    0
}

fn default_transport_status() -> String {
    "idle".to_string()
}

fn default_review_status() -> String {
    "none".to_string()
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub uid: u64,
    pub room_id: String,
    pub csrf: String,
    pub is_live: bool,
    #[serde(default)]
    pub live_status: Option<i64>,
    #[serde(default)]
    pub live_time: String,
    pub current_area_id: Option<u64>,
    #[serde(default)]
    pub current_area_names: Vec<String>,
    #[serde(default)]
    pub current_tags: Vec<String>,
    #[serde(default)]
    pub live_key: Option<String>,
    #[serde(default)]
    pub sub_session_key: Option<String>,
    #[serde(default)]
    pub from_cache: bool,
    #[serde(default)]
    pub last_sync_at: Option<i64>,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub stream_info: Option<serde_json::Value>,
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct TitleProfileState {
    #[serde(default)]
    pub submitted: String,
    #[serde(default)]
    pub effective: String,
    #[serde(default = "default_transport_status")]
    pub transport: String,
    #[serde(default = "default_review_status")]
    pub review: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct AreaProfileState {
    #[serde(default)]
    pub submitted_parent: String,
    #[serde(default)]
    pub submitted_child: String,
    #[serde(default)]
    pub submitted_area_id: Option<u64>,
    #[serde(default)]
    pub effective_parent: String,
    #[serde(default)]
    pub effective_child: String,
    #[serde(default)]
    pub effective_area_id: Option<u64>,
    #[serde(default = "default_transport_status")]
    pub transport: String,
    #[serde(default = "default_review_status")]
    pub review: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct TagsProfileState {
    #[serde(default)]
    pub submitted: Vec<String>,
    #[serde(default)]
    pub effective: Vec<String>,
    #[serde(default = "default_transport_status")]
    pub transport: String,
    #[serde(default = "default_review_status")]
    pub review: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverProfileState {
    #[serde(default)]
    pub submitted: String,
    #[serde(default)]
    pub effective: String,
    #[serde(default = "default_transport_status")]
    pub transport: String,
    #[serde(default = "default_review_status")]
    pub review: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct LiveProfileState {
    #[serde(default)]
    pub title: TitleProfileState,
    #[serde(default)]
    pub area: AreaProfileState,
    #[serde(default)]
    pub tags: TagsProfileState,
    #[serde(default)]
    pub cover: CoverProfileState,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct RecentArea {
    pub parent: String,
    pub child: String,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StopLiveSummaryRecord {
    #[serde(default)]
    pub live_key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub start_time: i64,
    #[serde(default)]
    pub end_time: i64,
    /// "manual" | "cut_off" | "remote_stop" | "unknown"
    #[serde(default)]
    pub end_reason: String,
    #[serde(default)]
    pub cut_off_reason: Option<String>,
    #[serde(default)]
    pub stats: Option<serde_json::Value>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub uid: String,
    pub uname: String,
    pub face: String,
    pub cookie: String,
    pub enc_cookie: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub enc_refresh_token: String,
    #[serde(rename = "roomId")]
    pub room_id: String,
    pub csrf: String,
    pub enc_csrf: String,
    pub level: i64,
    pub current_exp: i64,
    pub next_exp: i64,
    pub money: f64,
    pub bcoin: f64,
    pub following: i64,
    pub follower: i64,
    pub dynamic_count: i64,
    #[serde(default)]
    pub last_title: String,
    #[serde(default)]
    pub last_room_news: String,
    #[serde(default)]
    pub last_area_id: String,
    #[serde(default)]
    pub last_area_name: Vec<String>,
    #[serde(default)]
    pub last_tags: Vec<String>,
    #[serde(default)]
    pub last_cover: String,
    #[serde(default)]
    pub last_cover_asset: String,
    #[serde(default)]
    pub recent_areas: Vec<RecentArea>,
    #[serde(default)]
    pub live_profile_state: LiveProfileState,
    #[serde(default)]
    pub live_key: Option<String>,
    #[serde(default)]
    pub sub_session_key: Option<String>,
    #[serde(default)]
    pub stream_info: Option<serde_json::Value>,
    #[serde(default)]
    pub last_stop_live_summary: Option<StopLiveSummaryRecord>,
    #[serde(default)]
    pub login_invalid: bool,
    #[serde(default)]
    pub auth_fail_count: u32,
    #[serde(default)]
    pub last_auth_fail_at: i64,
}

pub fn sync_live_profile_state_defaults(user: &mut UserRecord) {
    if user.live_profile_state.title.submitted.is_empty() {
        user.live_profile_state.title.submitted = user.last_title.clone();
    }
    if user.live_profile_state.title.effective.is_empty() {
        user.live_profile_state.title.effective = user.last_title.clone();
    }
    if user.live_profile_state.title.transport.trim().is_empty() {
        user.live_profile_state.title.transport = default_transport_status();
    }
    if user.live_profile_state.title.review.trim().is_empty() {
        user.live_profile_state.title.review = default_review_status();
    }
    if user.live_profile_state.title.review == "none"
        && user.live_profile_state.title.transport == "synced"
        && user.live_profile_state.title.submitted == user.live_profile_state.title.effective
    {
        user.live_profile_state.title.message.clear();
    }

    if user.live_profile_state.area.submitted_parent.is_empty() {
        user.live_profile_state.area.submitted_parent =
            user.last_area_name.first().cloned().unwrap_or_default();
    }
    if user.live_profile_state.area.submitted_child.is_empty() {
        user.live_profile_state.area.submitted_child =
            user.last_area_name.get(1).cloned().unwrap_or_default();
    }
    if user.live_profile_state.area.submitted_area_id.is_none() {
        user.live_profile_state.area.submitted_area_id = user
            .last_area_id
            .parse::<u64>()
            .ok()
            .filter(|value| *value > 0);
    }
    if user.live_profile_state.area.effective_parent.is_empty() {
        user.live_profile_state.area.effective_parent =
            user.live_profile_state.area.submitted_parent.clone();
    }
    if user.live_profile_state.area.effective_child.is_empty() {
        user.live_profile_state.area.effective_child =
            user.live_profile_state.area.submitted_child.clone();
    }
    if user.live_profile_state.area.effective_area_id.is_none() {
        user.live_profile_state.area.effective_area_id =
            user.live_profile_state.area.submitted_area_id;
    }
    if user.live_profile_state.area.transport.trim().is_empty() {
        user.live_profile_state.area.transport = default_transport_status();
    }
    if user.live_profile_state.area.review.trim().is_empty() {
        user.live_profile_state.area.review = default_review_status();
    }

    if user.live_profile_state.tags.submitted.is_empty() && !user.last_tags.is_empty() {
        user.live_profile_state.tags.submitted = user.last_tags.clone();
    }
    if user.live_profile_state.tags.effective.is_empty() && !user.last_tags.is_empty() {
        user.live_profile_state.tags.effective = user.last_tags.clone();
    }
    if user.live_profile_state.tags.transport.trim().is_empty() {
        user.live_profile_state.tags.transport = default_transport_status();
    }
    if user.live_profile_state.tags.review.trim().is_empty() {
        user.live_profile_state.tags.review = default_review_status();
    }

    if user.live_profile_state.cover.submitted.is_empty() {
        user.live_profile_state.cover.submitted = user.last_cover.clone();
    }
    if user.live_profile_state.cover.effective.is_empty() {
        user.live_profile_state.cover.effective = user.last_cover.clone();
    }
    if user.live_profile_state.cover.transport.trim().is_empty() {
        user.live_profile_state.cover.transport = default_transport_status();
    }
    if user.live_profile_state.cover.review.trim().is_empty() {
        user.live_profile_state.cover.review = default_review_status();
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PersistConfig {
    pub users: HashMap<String, UserRecord>,
    pub current_uid: Option<String>,
    #[serde(default = "default_min_to_tray")]
    pub min_to_tray: bool,
    #[serde(default = "default_hide_dock_on_minimize")]
    pub hide_dock_on_minimize: bool,
    #[serde(default = "default_danmu_overlay_enabled")]
    pub danmu_overlay_enabled: bool,
    #[serde(default = "default_danmu_overlay_opacity")]
    pub danmu_overlay_opacity: u8,
    #[serde(default)]
    pub danmu_overlay_always_on_top: bool,
    #[serde(default = "default_live_control_mode")]
    pub live_control_mode: String,
    #[serde(default)]
    pub obs_ws_enabled: bool,
    #[serde(default = "default_obs_ws_url")]
    pub obs_ws_url: String,
    #[serde(default)]
    pub obs_ws_password: String,
    #[serde(default)]
    pub obs_ws_auto_start_on_live: bool,
    #[serde(default)]
    pub obs_ws_auto_stop_on_live_end: bool,
    #[serde(default)]
    pub on_live_start_command: String,
    #[serde(default)]
    pub on_live_stop_command: String,
    #[serde(default = "default_force_custom_push_url")]
    pub force_custom_push_url: bool,
    #[serde(default = "default_custom_push_url")]
    pub custom_push_url: String,
    #[serde(default)]
    pub ws_server_enabled: bool,
    #[serde(default = "default_ws_server_listen_addr")]
    pub ws_server_listen_addr: String,
    #[serde(default)]
    pub ws_server_auth_token: String,
    #[serde(default = "default_ws_server_bypass_token_for_loopback")]
    pub ws_server_bypass_token_for_loopback: bool,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default)]
    pub host_www: String,
    #[serde(default)]
    pub host_api: String,
    #[serde(default)]
    pub host_live_api: String,
    #[serde(default)]
    pub host_passport: String,
    #[serde(default)]
    pub host_live_web: String,
    #[serde(default)]
    pub cookie_domain: String,
    #[serde(default)]
    pub danmu_host: String,
    #[serde(default)]
    pub danmu_wss_port: u64,
    #[serde(default)]
    pub app_key: String,
    #[serde(default)]
    pub app_sec: String,
    #[serde(default)]
    pub http_user_agent: String,
    #[serde(default)]
    pub livehime_version_override: String,
    #[serde(default)]
    pub livehime_build_override: String,
    #[serde(default)]
    pub live_platform: String,
    #[serde(default = "default_filter_entry_effect")]
    pub filter_entry_effect: bool,
    #[serde(default)]
    pub filter_enter_msg: bool,
    #[serde(default = "default_filter_guard_status")]
    pub filter_guard_status: bool,
    #[serde(default = "default_filter_follow_share_msg")]
    pub filter_follow_share_msg: bool,
    #[serde(default = "default_tts_enabled")]
    pub tts_enabled: bool,
    #[serde(default = "default_tts_voice")]
    pub tts_voice: String,
    #[serde(default = "default_tts_rate")]
    pub tts_rate: String,
    #[serde(default = "default_tts_pitch")]
    pub tts_pitch: String,
    #[serde(default = "default_tts_volume")]
    pub tts_volume: u8,
    #[serde(default = "default_tts_device")]
    pub tts_device: String,
    #[serde(default = "default_tts_read_danmu")]
    pub tts_read_danmu: bool,
    #[serde(default = "default_tts_read_gift")]
    pub tts_read_gift: bool,
    #[serde(default = "default_tts_read_superchat")]
    pub tts_read_superchat: bool,
    #[serde(default = "default_tts_read_interact")]
    pub tts_read_interact: bool,
    #[serde(default = "default_tts_priority_queue_enabled")]
    pub tts_priority_queue_enabled: bool,
    #[serde(default = "default_tts_auto_priority_mode")]
    pub tts_auto_priority_mode: bool,
    #[serde(default = "default_tts_high_freq_threshold")]
    pub tts_high_freq_threshold: u32,
    #[serde(default = "default_tts_priority_guard")]
    pub tts_priority_guard: bool,
    #[serde(default = "default_tts_priority_gift")]
    pub tts_priority_gift: bool,
    #[serde(default = "default_tts_priority_superchat")]
    pub tts_priority_superchat: bool,
    #[serde(default = "default_tts_priority_high_rank")]
    pub tts_priority_high_rank: bool,
    #[serde(default = "default_live_client_version")]
    pub live_client_version: String,
    #[serde(default = "default_live_client_build")]
    pub live_client_build: u64,
    #[serde(default = "default_live_client_synced_at")]
    pub live_client_synced_at: i64,
    #[serde(default)]
    pub app_buvid: String,
    #[serde(default = "default_prefer_stream_protocol")]
    pub prefer_stream_protocol: String,
}

impl Default for PersistConfig {
    fn default() -> Self {
        Self {
            users: HashMap::new(),
            current_uid: None,
            min_to_tray: true,
            hide_dock_on_minimize: false,
            danmu_overlay_enabled: default_danmu_overlay_enabled(),
            danmu_overlay_opacity: default_danmu_overlay_opacity(),
            danmu_overlay_always_on_top: false,
            filter_entry_effect: default_filter_entry_effect(),
            filter_enter_msg: false,
            filter_guard_status: default_filter_guard_status(),
            filter_follow_share_msg: false,
            tts_enabled: default_tts_enabled(),
            tts_voice: default_tts_voice(),
            tts_rate: default_tts_rate(),
            tts_pitch: default_tts_pitch(),
            tts_volume: default_tts_volume(),
            tts_device: default_tts_device(),
            tts_read_danmu: default_tts_read_danmu(),
            tts_read_gift: default_tts_read_gift(),
            tts_read_superchat: default_tts_read_superchat(),
            tts_read_interact: default_tts_read_interact(),
            tts_priority_queue_enabled: default_tts_priority_queue_enabled(),
            tts_auto_priority_mode: default_tts_auto_priority_mode(),
            tts_high_freq_threshold: default_tts_high_freq_threshold(),
            tts_priority_guard: default_tts_priority_guard(),
            tts_priority_gift: default_tts_priority_gift(),
            tts_priority_superchat: default_tts_priority_superchat(),
            tts_priority_high_rank: default_tts_priority_high_rank(),
            live_control_mode: default_live_control_mode(),
            obs_ws_enabled: false,
            obs_ws_url: default_obs_ws_url(),
            obs_ws_password: String::new(),
            obs_ws_auto_start_on_live: false,
            obs_ws_auto_stop_on_live_end: false,
            on_live_start_command: String::new(),
            on_live_stop_command: String::new(),
            force_custom_push_url: default_force_custom_push_url(),
            custom_push_url: default_custom_push_url(),
            ws_server_enabled: false,
            ws_server_listen_addr: default_ws_server_listen_addr(),
            ws_server_auth_token: String::new(),
            ws_server_bypass_token_for_loopback: default_ws_server_bypass_token_for_loopback(),
            locale: default_locale(),
            host_www: String::new(),
            host_api: String::new(),
            host_live_api: String::new(),
            host_passport: String::new(),
            host_live_web: String::new(),
            cookie_domain: String::new(),
            danmu_host: String::new(),
            danmu_wss_port: 0,
            app_key: String::new(),
            app_sec: String::new(),
            http_user_agent: String::new(),
            livehime_version_override: String::new(),
            livehime_build_override: String::new(),
            live_platform: String::new(),
            live_client_version: default_live_client_version(),
            live_client_build: default_live_client_build(),
            live_client_synced_at: default_live_client_synced_at(),
            app_buvid: String::new(),
            prefer_stream_protocol: default_prefer_stream_protocol(),
        }
    }
}

pub fn default_filter_follow_share_msg() -> bool {
    false
}

pub fn default_tts_enabled() -> bool {
    false
}

pub fn default_tts_voice() -> String {
    crate::constants::DEFAULT_TTS_VOICE.to_string()
}

pub fn default_tts_rate() -> String {
    "+0%".to_string()
}

pub fn default_tts_pitch() -> String {
    "+0Hz".to_string()
}

pub fn default_tts_volume() -> u8 {
    100
}

pub fn default_tts_device() -> String {
    "default".to_string()
}

pub fn default_tts_read_danmu() -> bool {
    true
}

pub fn default_tts_read_gift() -> bool {
    true
}

pub fn default_tts_read_superchat() -> bool {
    true
}

pub fn default_tts_read_interact() -> bool {
    false
}

pub fn default_tts_priority_queue_enabled() -> bool {
    true
}

pub fn default_tts_auto_priority_mode() -> bool {
    false
}

pub fn default_tts_high_freq_threshold() -> u32 {
    3
}

pub fn default_tts_priority_guard() -> bool {
    true
}

pub fn default_tts_priority_gift() -> bool {
    true
}

pub fn default_tts_priority_superchat() -> bool {
    true
}

pub fn default_tts_priority_high_rank() -> bool {
    true
}


pub fn default_min_to_tray() -> bool {
    true
}

pub fn default_hide_dock_on_minimize() -> bool {
    false
}

pub fn default_filter_entry_effect() -> bool {
    true
}

pub fn default_filter_guard_status() -> bool {
    true
}

pub fn default_live_control_mode() -> String {
    "none".to_string()
}

pub fn default_force_custom_push_url() -> bool {
    true
}

pub fn default_custom_push_url() -> String {
    "rtmp://live-push.bilivideo.com/live-bvc/".to_string()
}

pub fn default_obs_ws_url() -> String {
    "ws://127.0.0.1:4455".to_string()
}

pub fn default_locale() -> String {
    "auto".to_string()
}

pub fn default_ws_server_listen_addr() -> String {
    "127.0.0.1:12450".to_string()
}

pub fn default_ws_server_bypass_token_for_loopback() -> bool {
    true
}

pub fn default_danmu_overlay_enabled() -> bool {
    true
}

pub fn default_danmu_overlay_opacity() -> u8 {
    55
}

pub fn default_prefer_stream_protocol() -> String {
    crate::constants::DEFAULT_PREFER_STREAM_PROTOCOL.to_string()
}

#[derive(Deserialize)]
pub struct SetStreamTimeShiftReq {
    pub time_shift: i64,
}

#[derive(Deserialize)]
pub struct PollReq {
    pub key: String,
}

#[derive(Deserialize)]
pub struct UpdateAreaReq {
    pub parent: String,
    pub child: String,
}

#[derive(Deserialize)]
pub struct UpdateTitleReq {
    pub title: String,
}

#[derive(Deserialize)]
pub struct UpdateRoomNewsReq {
    pub content: String,
}

#[derive(Deserialize)]
pub struct CreateLiveReserveReq {
    pub title: String,
    pub live_plan_start_time: i64,
    #[serde(default)]
    pub create_dynamic: Option<bool>,
}

#[derive(Deserialize)]
pub struct UpdateTagsReq {
    pub tags: String,
}

#[derive(Deserialize)]
pub struct AddLiveTagReq {
    pub tag: String,
}

#[derive(Deserialize)]
pub struct RemoveLiveTagReq {
    pub tag: String,
}

#[derive(Deserialize)]
pub struct UpdateLiveCoverReq {
    pub cover: String,
    #[serde(default)]
    pub visit_id: Option<String>,
}

#[derive(Deserialize)]
pub struct GetLiveCoverAdviceReq {
    pub cover_url: String,
}

#[derive(Deserialize)]
pub struct GetCoverDataUrlReq {
    pub cover_url: String,
}

#[derive(Deserialize)]
pub struct UploadLiveCoverReq {
    pub data_url: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
}

#[derive(Deserialize)]
pub struct UploadLiveCoverFileReq {
    pub path: String,
}

#[derive(Deserialize)]
pub struct DanmuReq {
    pub msg: String,
}

#[derive(Deserialize)]
pub struct CreateLiveVoteReq {
    pub question: String,
    pub option_a: String,
    pub option_b: String,
    pub duration: u32,
    #[serde(default)]
    pub template_id: Option<u64>,
}

#[derive(Deserialize)]
pub struct TerminateLiveVoteReq {
    pub interaction_id: u64,
}

#[derive(Deserialize)]
pub struct AddSilentUserReq {
    pub tuid: u64,
    #[serde(default)]
    pub msg: Option<String>,
    pub hour: i32,
}

#[derive(Deserialize)]
pub struct GetSilentUserListReq {
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Deserialize)]
pub struct RemoveSilentUserReq {
    pub id: u64,
}

#[derive(Deserialize)]
pub struct AddBlackUserReq {
    pub fid: u64,
}

#[derive(Deserialize)]
pub struct GetBlackUserListReq {
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
}

#[derive(Deserialize)]
pub struct RemoveBlackUserReq {
    pub fid: u64,
}

#[derive(Deserialize)]
pub struct AddRoomAdminReq {
    pub uid: u64,
}

#[derive(Deserialize)]
pub struct GetRoomAdminListReq {
    #[serde(default)]
    pub page: Option<u32>,
}

#[derive(Deserialize)]
pub struct RemoveRoomAdminReq {
    pub uid: u64,
}

#[derive(Deserialize)]
pub struct UidReq {
    pub uid: String,
}

#[derive(Deserialize)]
pub struct AppConfigReq {
    pub key: String,
    pub value: serde_json::Value,
}

#[derive(Deserialize)]
pub struct AppConfigsReq {
    pub values: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
pub struct QrRenderReq {
    pub content: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub margin: Option<u32>,
}

#[derive(Deserialize)]
pub struct AppLogReq {
    pub message: String,
}
