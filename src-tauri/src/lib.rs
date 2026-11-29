mod commands;
mod host;
mod tray;
mod window;

use commands::{
    add_black_user, add_live_tag, add_room_admin, add_silent_user, clear_app_logs,
    create_live_reserve, create_live_vote, generate_http_user_agent, get_account_list,
    get_app_config, get_app_logs, get_audio_output_devices, get_black_user_list,
    get_cover_data_url, get_linkage_status, get_live_cover_advice, get_live_cover_history,
    get_live_dashboard_snapshot, get_live_emoticons, get_live_online_rank, get_live_tags,
    get_live_vote_history, get_live_vote_panel, get_login_qrcode, get_partitions,
    get_recent_danmu, get_room_admin_list, get_session, get_silent_user_list, get_tts_voices,
    get_version, hide_danmu_overlay, load_saved_config, logout, poll_login_status, push_app_log,
    refresh_current_user, refresh_live_client_version, refresh_tray_menu, remove_black_user,
    remove_live_tag, remove_room_admin, remove_silent_user, render_qrcode, restart_app,
    reveal_main_window,
    send_danmu, set_app_config, set_app_configs, set_danmu_overlay_pinned, set_stream_time_shift,
    show_danmu_overlay, start_danmu_monitor, start_live_flow, stop_danmu_monitor, stop_live_flow,
    stop_tts_speech, switch_account, sync_live_room_profile, sync_live_status, terminate_live_vote,
    test_tts_speech, update_area, update_live_cover, update_live_tags, update_room_news,
    update_title, upload_live_cover, upload_live_cover_file, get_stream_time_shift,
};
use host::{runtime_host, TauriRuntimeHost};
use openblive_service::state::AppState;
use openblive_service::{auth, bootstrap_app_state, init_tts_host, live, state_event, system, ws_server};
#[cfg(target_os = "macos")]
use tauri::TitleBarStyle;
use tauri::{webview::PageLoadEvent, Manager};
use tokio::time::Duration;

#[cfg(target_os = "macos")]
fn ensure_macos_main_window_titlebar_overlay(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if let Err(error) = window.set_title_bar_style(TitleBarStyle::Overlay) {
        log::warn!("set main window title bar style to overlay failed: {error}");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let app_state = bootstrap_app_state();

    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .targets([tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::LogDir {
                        file_name: Some("runtime".to_string()),
                    },
                )])
                .level(tauri_plugin_log::log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::reveal_main_window(app);
        }))
        .on_page_load(|webview, payload| {
            if webview.label() != "main" {
                return;
            }
            if let PageLoadEvent::Finished = payload.event() {
                let app_handle = webview.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let state = app_handle.state::<AppState>();
                    window::sync_overlay_window_from_config(app_handle.clone(), &state).await;
                });
            }
        })
        .manage(app_state);

    let app = builder
        .setup(|app| {
            #[cfg(target_os = "macos")]
            ensure_macos_main_window_titlebar_overlay(app.handle());
            window::restore_main_window_state(app.handle());

            init_tts_host(runtime_host(app.handle()));

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = app_handle.state::<AppState>();
                if let Err(error) = live::refresh_live_client_version_inner(&state).await {
                    log::warn!("refresh live client version on startup failed: {error}");
                }
            });

            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let host = runtime_host(&app_handle);
                let state = app_handle.state::<AppState>();
                system::ensure_obs_ws_keepalive_task(state.inner().clone()).await;
                ws_server::sync_ws_server_from_config(host.clone(), &state).await;
                live::ensure_auto_start_danmu_monitor(
                    &host,
                    &state,
                    "app.startup.auto_start_danmu_monitor",
                )
                .await;

                let first = auth::refresh_all_account_profiles_inner(host.as_ref(), &state).await;
                log::info!("[auth][batch][profile] startup refresh: {}", first);

                let mut ticker = tokio::time::interval(Duration::from_secs(15 * 60));
                loop {
                    ticker.tick().await;
                    let result =
                        auth::refresh_all_account_profiles_inner(host.as_ref(), &state).await;
                    log::info!("[auth][batch][profile] periodic refresh: {}", result);
                }
            });

            let app_handle_bg = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let host = TauriRuntimeHost::new(app_handle_bg.clone());
                let state = app_handle_bg.state::<AppState>();
                let is_logged_in = {
                    let runtime = state.runtime.lock().await;
                    runtime.config.current_uid.is_some()
                };
                let mut last_is_live = false;
                if is_logged_in {
                    last_is_live = live::sync_live_status_runtime(&state).await.is_live;
                    if let Err(err) = live::sync_live_room_profile_runtime(&state, false).await {
                        log::warn!("[startup][profile] sync failed: {err}");
                    }
                    if let Err(err) = live::get_live_emoticons(&state).await {
                        log::warn!("[startup][emoticons] preload failed: {err}");
                    }
                }

                tokio::time::sleep(Duration::from_secs(3)).await;
                let mut ticker = tokio::time::interval(Duration::from_secs(15));
                let mut tick_count: u64 = 0;
                loop {
                    ticker.tick().await;
                    tick_count = tick_count.wrapping_add(1);
                    let (is_logged_in, session_is_live) = {
                        let runtime = state.runtime.lock().await;
                        (
                            runtime.config.current_uid.is_some(),
                            runtime.session.is_live,
                        )
                    };
                    if !is_logged_in {
                        last_is_live = false;
                        continue;
                    }

                    let effective_is_live = last_is_live || session_is_live;
                    let should_sync_status = effective_is_live || tick_count.is_multiple_of(4);
                    let should_sync_profile = tick_count.is_multiple_of(12);
                    let mut did_sync = false;

                    if should_sync_status {
                        let session = live::sync_live_status_runtime(&state).await;
                        last_is_live = session.is_live;
                        did_sync = true;
                        if session.is_live && tick_count.is_multiple_of(2) {
                            if let Err(err) = live::get_live_online_rank_runtime(&state).await {
                                log::warn!("[background][online_rank] sync failed: {err}");
                            }
                        }
                    }

                    if should_sync_profile {
                        if let Err(err) =
                            live::sync_live_room_profile_runtime(&state, false).await
                        {
                            log::warn!("[background][profile] sync failed: {err}");
                        }
                        did_sync = true;
                    }

                    if did_sync {
                        state_event::emit_runtime_snapshot(&host, &state, "background.poll").await;
                        tray::refresh_tray_menu(&app_handle_bg);
                    }
                }
            });

            if let Err(error) = tray::setup_tray(app) {
                log::warn!("setup tray failed: {error}");
            }
            Ok(())
        })
        .on_menu_event(|app, event| {
            tray::on_tray_menu_event(app, &event);
        })
        .on_tray_icon_event(|app, event| {
            tray::on_tray_icon_event(app, &event);
        })
        .on_window_event(|window, event| {
            window::on_window_event(window, event);
            tray::on_window_event(window, event);
        })
        .invoke_handler(tauri::generate_handler![
            get_login_qrcode,
            poll_login_status,
            load_saved_config,
            refresh_current_user,
            get_account_list,
            refresh_live_client_version,
            switch_account,
            logout,
            get_partitions,
            sync_live_room_profile,
            sync_live_status,
            update_area,
            update_title,
            update_room_news,
            create_live_reserve,
            update_live_tags,
            get_live_tags,
            get_live_cover_history,
            get_live_cover_advice,
            get_cover_data_url,
            upload_live_cover,
            upload_live_cover_file,
            update_live_cover,
            add_live_tag,
            remove_live_tag,
            start_live_flow,
            stop_live_flow,
            start_danmu_monitor,
            stop_danmu_monitor,
            get_stream_time_shift,
            set_stream_time_shift,
            send_danmu,
            get_live_emoticons,
            get_live_dashboard_snapshot,
            get_live_online_rank,
            add_silent_user,
            get_silent_user_list,
            remove_silent_user,
            add_black_user,
            get_black_user_list,
            remove_black_user,
            add_room_admin,
            get_room_admin_list,
            remove_room_admin,
            get_live_vote_panel,
            get_live_vote_history,
            create_live_vote,
            terminate_live_vote,
            get_recent_danmu,
            get_session,
            get_app_config,
            generate_http_user_agent,
            get_linkage_status,
            set_app_config,
            set_app_configs,
            refresh_tray_menu,
            reveal_main_window,
            restart_app,
            show_danmu_overlay,
            hide_danmu_overlay,
            set_danmu_overlay_pinned,
            get_version,
            render_qrcode,
            push_app_log,
            get_app_logs,
            clear_app_logs,
            get_tts_voices,
            get_audio_output_devices,
            test_tts_speech,
            stop_tts_speech
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = _event
        {
            tray::on_reopen_event(_app_handle, has_visible_windows);
        }
    });
}
