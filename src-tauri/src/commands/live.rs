use crate::host::{runtime_host, TauriRuntimeHost};
use openblive_core::constants::CmdResult;
use openblive_core::models::{
    AddBlackUserReq, AddLiveTagReq, AddRoomAdminReq, AddSilentUserReq, CreateLiveReserveReq,
    CreateLiveVoteReq, DanmuReq, GetBlackUserListReq, GetCoverDataUrlReq, GetLiveCoverAdviceReq,
    GetRoomAdminListReq, GetSilentUserListReq, RemoveBlackUserReq, RemoveLiveTagReq,
    RemoveRoomAdminReq, RemoveSilentUserReq, SetStreamTimeShiftReq, TerminateLiveVoteReq,
    UpdateAreaReq, UpdateLiveCoverReq, UpdateRoomNewsReq, UpdateTagsReq, UpdateTitleReq,
    UploadLiveCoverFileReq, UploadLiveCoverReq,
};
use openblive_service::live;
use openblive_service::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn get_recent_danmu(state: State<'_, AppState>) -> CmdResult {
    live::get_recent_danmu(&state).await
}

#[tauri::command]
pub async fn sync_live_status(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    let host = TauriRuntimeHost::new(app);
    live::sync_live_status(&host, &state).await
}

#[tauri::command]
pub async fn refresh_live_client_version(state: State<'_, AppState>) -> CmdResult {
    live::refresh_live_client_version(&state).await
}

#[tauri::command]
pub async fn sync_live_room_profile(
    accept_remote: Option<bool>,
    state: State<'_, AppState>,
) -> CmdResult {
    live::sync_live_room_profile(accept_remote, &state).await
}

#[tauri::command]
pub async fn get_partitions(state: State<'_, AppState>) -> CmdResult {
    live::get_partitions(&state).await
}

#[tauri::command]
pub async fn update_area(req: UpdateAreaReq, state: State<'_, AppState>) -> CmdResult {
    live::update_area(req, &state).await
}

#[tauri::command]
pub async fn update_title(req: UpdateTitleReq, state: State<'_, AppState>) -> CmdResult {
    live::update_title(req, &state).await
}

#[tauri::command]
pub async fn update_room_news(req: UpdateRoomNewsReq, state: State<'_, AppState>) -> CmdResult {
    live::update_room_news(req, &state).await
}

#[tauri::command]
pub async fn create_live_reserve(
    req: CreateLiveReserveReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::create_live_reserve(req, &state).await
}

#[tauri::command]
pub async fn update_live_tags(req: UpdateTagsReq, state: State<'_, AppState>) -> CmdResult {
    live::update_live_tags(req, &state).await
}

#[tauri::command]
pub async fn get_live_tags(state: State<'_, AppState>) -> CmdResult {
    live::get_live_tags(&state).await
}

#[tauri::command]
pub async fn get_live_cover_history(state: State<'_, AppState>) -> CmdResult {
    live::get_live_cover_history(&state).await
}

#[tauri::command]
pub async fn get_live_cover_advice(
    req: GetLiveCoverAdviceReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::get_live_cover_advice(req, &state).await
}

#[tauri::command]
pub async fn get_cover_data_url(req: GetCoverDataUrlReq, state: State<'_, AppState>) -> CmdResult {
    live::get_cover_data_url(req, &state).await
}

#[tauri::command]
pub async fn upload_live_cover(req: UploadLiveCoverReq, state: State<'_, AppState>) -> CmdResult {
    live::upload_live_cover(req, &state).await
}

#[tauri::command]
pub async fn upload_live_cover_file(
    req: UploadLiveCoverFileReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::upload_live_cover_file(req, &state).await
}

#[tauri::command]
pub async fn update_live_cover(req: UpdateLiveCoverReq, state: State<'_, AppState>) -> CmdResult {
    live::update_live_cover(req, &state).await
}

#[tauri::command]
pub async fn add_live_tag(req: AddLiveTagReq, state: State<'_, AppState>) -> CmdResult {
    live::add_live_tag(req, &state).await
}

#[tauri::command]
pub async fn remove_live_tag(req: RemoveLiveTagReq, state: State<'_, AppState>) -> CmdResult {
    live::remove_live_tag(req, &state).await
}

#[tauri::command]
pub async fn start_live_flow(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    live::start_live_flow(&runtime_host(&app), &state).await
}

#[tauri::command]
pub async fn stop_live_flow(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    live::stop_live_flow(&runtime_host(&app), &state).await
}

#[tauri::command]
pub async fn send_danmu(req: DanmuReq, state: State<'_, AppState>) -> CmdResult {
    live::send_danmu(req, &state).await
}

#[tauri::command]
pub async fn get_live_emoticons(state: State<'_, AppState>) -> CmdResult {
    live::get_live_emoticons(&state).await
}

#[tauri::command]
pub async fn get_live_dashboard_snapshot(state: State<'_, AppState>) -> CmdResult {
    live::get_live_dashboard_snapshot(&state).await
}

#[tauri::command]
pub async fn get_live_vote_panel(state: State<'_, AppState>) -> CmdResult {
    live::get_live_vote_panel(&state).await
}

#[tauri::command]
pub async fn get_live_vote_history(state: State<'_, AppState>) -> CmdResult {
    live::get_live_vote_history(&state).await
}

#[tauri::command]
pub async fn get_live_online_rank(state: State<'_, AppState>) -> CmdResult {
    live::get_live_online_rank(&state).await
}

#[tauri::command]
pub async fn add_silent_user(req: AddSilentUserReq, state: State<'_, AppState>) -> CmdResult {
    live::add_silent_user(req, &state).await
}

#[tauri::command]
pub async fn get_silent_user_list(
    req: GetSilentUserListReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::get_silent_user_list(req, &state).await
}

#[tauri::command]
pub async fn remove_silent_user(
    req: RemoveSilentUserReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::remove_silent_user(req, &state).await
}

#[tauri::command]
pub async fn add_black_user(req: AddBlackUserReq, state: State<'_, AppState>) -> CmdResult {
    live::add_black_user(req, &state).await
}

#[tauri::command]
pub async fn get_black_user_list(
    req: GetBlackUserListReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::get_black_user_list(req, &state).await
}

#[tauri::command]
pub async fn remove_black_user(req: RemoveBlackUserReq, state: State<'_, AppState>) -> CmdResult {
    live::remove_black_user(req, &state).await
}

#[tauri::command]
pub async fn add_room_admin(req: AddRoomAdminReq, state: State<'_, AppState>) -> CmdResult {
    live::add_room_admin(req, &state).await
}

#[tauri::command]
pub async fn get_room_admin_list(
    req: GetRoomAdminListReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::get_room_admin_list(req, &state).await
}

#[tauri::command]
pub async fn remove_room_admin(req: RemoveRoomAdminReq, state: State<'_, AppState>) -> CmdResult {
    live::remove_room_admin(req, &state).await
}

#[tauri::command]
pub async fn create_live_vote(req: CreateLiveVoteReq, state: State<'_, AppState>) -> CmdResult {
    live::create_live_vote(req, &state).await
}

#[tauri::command]
pub async fn terminate_live_vote(
    req: TerminateLiveVoteReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::terminate_live_vote(req, &state).await
}

#[tauri::command]
pub async fn start_danmu_monitor(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    live::start_danmu_monitor(&runtime_host(&app), &state).await
}

#[tauri::command]
pub async fn stop_danmu_monitor(app: AppHandle, state: State<'_, AppState>) -> CmdResult {
    let host = TauriRuntimeHost::new(app);
    live::stop_danmu_monitor(&host, &state).await
}

#[tauri::command]
pub async fn get_stream_time_shift(state: State<'_, AppState>) -> CmdResult {
    live::get_stream_time_shift(&state).await
}

#[tauri::command]
pub async fn set_stream_time_shift(
    req: SetStreamTimeShiftReq,
    state: State<'_, AppState>,
) -> CmdResult {
    live::set_stream_time_shift(req, &state).await
}
