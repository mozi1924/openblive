pub use openblive_tts::*;

pub fn set_app_handle(app: &tauri::AppHandle) {
    let app_handle = app.clone();
    openblive_tts::set_playback_callback(std::sync::Arc::new(move |playing, source| {
        crate::state_event::emit_tts_playback_state(&app_handle, playing, source);
    }));
}
