use openblive_core::constants::CmdResult;
use openblive_core::response::wrap_ok;
use openblive_service::state::AppState;
use serde::Deserialize;
use serde_json::json;
use tauri::State;

#[derive(Deserialize)]
pub struct TestTtsReq {
    pub text: Option<String>,
}

#[tauri::command]
pub async fn get_tts_voices() -> CmdResult {
    let voices = openblive_tts::list_voices_dynamic().await;
    Ok(wrap_ok(json!({ "voices": voices })))
}

#[tauri::command]
pub async fn get_audio_output_devices() -> CmdResult {
    let devices = openblive_tts::list_audio_output_devices();
    Ok(wrap_ok(json!({ "devices": devices })))
}

#[tauri::command]
pub async fn test_tts_speech(state: State<'_, AppState>, req: Option<TestTtsReq>) -> CmdResult {
    let config = {
        let runtime = state.runtime.lock().await;
        runtime.config.clone()
    };
    let text = req.and_then(|r| r.text);
    openblive_tts::enqueue_test_speech(&config, text);
    Ok(wrap_ok(json!({ "status": "ok" })))
}

#[tauri::command]
pub fn stop_tts_speech() -> CmdResult {
    openblive_tts::stop_tts();
    Ok(wrap_ok(json!({ "status": "ok" })))
}
