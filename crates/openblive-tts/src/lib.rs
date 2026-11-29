pub mod engine;
pub mod player;
pub mod queue;
pub mod types;
pub mod voices;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use openblive_core::models::PersistConfig;

pub use player::list_audio_output_devices;
pub use types::{TtsPriority, TtsSpeechTask, TtsVoice};
pub use voices::{list_supported_voices, list_voices_dynamic};

type PlaybackCallback = Arc<dyn Fn(bool, &str) + Send + Sync>;

static PLAYBACK_CALLBACK: OnceLock<PlaybackCallback> = OnceLock::new();
static PLAY_EPOCH: AtomicU64 = AtomicU64::new(0);
static PLAY_EPOCH_NOTIFY: OnceLock<tokio::sync::Notify> = OnceLock::new();
static WORKER_STARTED: AtomicBool = AtomicBool::new(false);

fn epoch_notify() -> &'static tokio::sync::Notify {
    PLAY_EPOCH_NOTIFY.get_or_init(tokio::sync::Notify::new)
}

pub(crate) fn bump_play_epoch() -> u64 {
    let next = PLAY_EPOCH.fetch_add(1, Ordering::SeqCst) + 1;
    epoch_notify().notify_waiters();
    next
}

pub(crate) async fn wait_for_epoch_change(expected_epoch: u64) {
    let notify = epoch_notify();
    loop {
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if PLAY_EPOCH.load(Ordering::SeqCst) != expected_epoch {
            return;
        }
        notified.await;
    }
}

pub fn set_playback_callback(cb: PlaybackCallback) {
    let _ = PLAYBACK_CALLBACK.set(cb);
}

fn emit_playback_state(playing: bool, source: &str) {
    if let Some(cb) = PLAYBACK_CALLBACK.get() {
        cb(playing, source);
    }
}

pub fn stop_tts() {
    bump_play_epoch();
    player::stop_current_sink();
    queue::TtsQueueManager::global().clear();
    emit_playback_state(false, "test");
}

pub fn warmup_tts() {
    init_tts_worker();
    if let Err(err) = engine::warmup_client() {
        log::warn!("[tts] warmup failed: {err}");
    }
}

pub fn init_tts_worker() {
    if WORKER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    tokio::spawn(async move {
        let q_mgr = queue::TtsQueueManager::global();
        loop {
            let task = q_mgr.pop().await;
            if task.text.trim().is_empty() {
                continue;
            }
            let task_epoch = task.epoch;
            if task_epoch != PLAY_EPOCH.load(Ordering::SeqCst) {
                continue;
            }
            emit_playback_state(true, &task.source);
            let source = task.source.clone();
            if let Err(err) = engine::process_speech_task(task, &PLAY_EPOCH).await {
                log::warn!("[tts] speech processing error: {err}");
            }
            if task_epoch == PLAY_EPOCH.load(Ordering::SeqCst) {
                emit_playback_state(false, &source);
            }
        }
    });
}

pub fn enqueue_speech_with_priority(
    config: &PersistConfig,
    text: String,
    priority: TtsPriority,
) {
    if !config.tts_enabled || text.trim().is_empty() {
        return;
    }
    init_tts_worker();

    let q_mgr = queue::TtsQueueManager::global();
    if !q_mgr.should_accept_speech(config, priority) {
        return;
    }

    let task = TtsSpeechTask {
        text,
        voice: config.tts_voice.clone(),
        rate: config.tts_rate.clone(),
        pitch: config.tts_pitch.clone(),
        volume: config.tts_volume,
        device: config.tts_device.clone(),
        source: "danmu".to_string(),
        priority,
        task_id: 0,
        epoch: PLAY_EPOCH.load(Ordering::SeqCst),
    };

    q_mgr.push(task);
}

pub fn enqueue_test_speech(config: &PersistConfig, custom_text: Option<String>) {
    init_tts_worker();
    let epoch = bump_play_epoch();
    player::stop_current_sink();

    let text = custom_text
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "这是一条直播信息流朗读测试消息。".to_string());

    let task = TtsSpeechTask {
        text,
        voice: config.tts_voice.clone(),
        rate: config.tts_rate.clone(),
        pitch: config.tts_pitch.clone(),
        volume: config.tts_volume,
        device: config.tts_device.clone(),
        source: "test".to_string(),
        priority: TtsPriority::High,
        task_id: 0,
        epoch,
    };

    queue::TtsQueueManager::global().push(task);
}
