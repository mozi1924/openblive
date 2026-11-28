use anyhow::{anyhow, Result};
use edge_tts_rust::{EdgeTtsClient, SpeakOptions, DEFAULT_OUTPUT_FORMAT_MP3};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::player::play_audio;
use super::types::TtsSpeechTask;

static CLIENT_CACHE: OnceLock<Arc<Mutex<Option<EdgeTtsClient>>>> = OnceLock::new();

pub fn get_client_cache() -> &'static Arc<Mutex<Option<EdgeTtsClient>>> {
    CLIENT_CACHE.get_or_init(|| Arc::new(Mutex::new(None)))
}

pub fn get_or_create_client() -> Result<EdgeTtsClient> {
    let cache = get_client_cache();
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref client) = *guard {
        return Ok(client.clone());
    }
    let new_client = EdgeTtsClient::builder()
        .default_output_format(DEFAULT_OUTPUT_FORMAT_MP3)
        .build()
        .map_err(|e| anyhow!("Failed to init EdgeTtsClient: {e}"))?;
    *guard = Some(new_client.clone());
    Ok(new_client)
}

pub(crate) fn build_speak_options(task: &TtsSpeechTask) -> SpeakOptions {
    let defaults = SpeakOptions::default();
    let voice_name = if task.voice.trim().is_empty() {
        openblive_core::constants::DEFAULT_TTS_VOICE.to_string()
    } else {
        task.voice.trim().to_string()
    };
    let rate = if task.rate.trim().is_empty() {
        defaults.rate.clone()
    } else {
        task.rate.trim().to_string()
    };
    let pitch = if task.pitch.trim().is_empty() {
        defaults.pitch.clone()
    } else {
        task.pitch.trim().to_string()
    };

    SpeakOptions {
        voice: voice_name,
        rate,
        pitch,
        output_format: DEFAULT_OUTPUT_FORMAT_MP3.to_string(),
        ..defaults
    }
}

pub async fn process_speech_task(
    task: TtsSpeechTask,
    play_epoch: &'static AtomicU64,
) -> Result<()> {
    let client = get_or_create_client()?;
    let options = build_speak_options(&task);

    // Do not expose the network stream directly to rodio. Rodio pulls samples on
    // its real-time audio thread; a Read implementation that waits for the next
    // websocket chunk can therefore starve the output callback and cause audible
    // stutters. edge-tts-rust collects the websocket stream asynchronously here,
    // then rodio receives an in-memory MP3 source with non-blocking reads.
    let result = client
        .synthesize(task.text.clone(), options)
        .await
        .map_err(|e| anyhow!("TTS synthesis error: {e}"))?;

    if task.epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    let device_name = task.device.clone();
    let volume = task.volume;
    let epoch = task.epoch;

    play_audio(result.audio, epoch, play_epoch, &device_name, volume)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TtsPriority;
    use rodio::Decoder;
    use std::io::Cursor;

    #[test]
    fn build_speak_options_requests_mp3_format() {
        let task = TtsSpeechTask {
            text: "测试".to_string(),
            voice: String::new(),
            rate: String::new(),
            pitch: String::new(),
            volume: 100,
            device: "default".to_string(),
            source: "test".to_string(),
            priority: TtsPriority::High,
            task_id: 1,
            epoch: 1,
        };

        let options = build_speak_options(&task);
        assert_eq!(options.output_format, DEFAULT_OUTPUT_FORMAT_MP3);
        assert_eq!(
            options.voice,
            openblive_core::constants::DEFAULT_TTS_VOICE
        );
    }

    #[tokio::test]
    #[ignore = "hits live Microsoft Edge TTS endpoint over network"]
    async fn live_edge_tts_synthesizes_decodable_mp3() {
        let client = get_or_create_client().expect("EdgeTtsClient should initialize");
        let task = TtsSpeechTask {
            text: "这是一条直播信息流朗读测试消息。".to_string(),
            voice: openblive_core::constants::DEFAULT_TTS_VOICE.to_string(),
            rate: "+0%".to_string(),
            pitch: "+0Hz".to_string(),
            volume: 100,
            device: "default".to_string(),
            source: "test".to_string(),
            priority: TtsPriority::High,
            task_id: 1,
            epoch: 1,
        };
        let options = build_speak_options(&task);
        let result = client
            .synthesize(task.text, options)
            .await
            .expect("live Edge TTS synthesis should succeed");
        assert!(!result.audio.is_empty(), "synthesized audio should not be empty");
        assert!(
            Decoder::new_mp3(Cursor::new(result.audio)).is_ok(),
            "synthesized audio should decode as valid MP3"
        );
    }
}
