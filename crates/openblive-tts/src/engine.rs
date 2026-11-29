use anyhow::{anyhow, Result};
use edge_tts_rust::{EdgeTtsClient, SpeakOptions, SynthesisEvent, DEFAULT_OUTPUT_FORMAT_OPUS};
use futures_util::StreamExt;
use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::num::NonZero;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia_opus::OpusDecoder;
use tokio::sync::oneshot;

use super::player::{play_pcm_stream, PcmStreamSource};
use super::types::TtsSpeechTask;

const WS_POOL_SIZE: usize = 2;
const WS_IDLE_TTL: Duration = Duration::from_secs(30);

type CachedClient = Option<(EdgeTtsClient, Instant)>;

static CLIENT_CACHE: OnceLock<Arc<Mutex<CachedClient>>> = OnceLock::new();

fn get_client_cache() -> &'static Arc<Mutex<CachedClient>> {
    CLIENT_CACHE.get_or_init(|| Arc::new(Mutex::new(None)))
}

fn build_client() -> Result<EdgeTtsClient> {
    let has_runtime = tokio::runtime::Handle::try_current().is_ok();
    EdgeTtsClient::builder()
        .default_output_format(DEFAULT_OUTPUT_FORMAT_OPUS)
        .ws_pool_size(WS_POOL_SIZE)
        .ws_idle_ttl(WS_IDLE_TTL)
        .ws_warmup(has_runtime)
        .request_chunk_reuse(true)
        .build()
        .map_err(|e| anyhow!("Failed to init EdgeTtsClient: {e}"))
}

pub fn get_or_create_client() -> Result<EdgeTtsClient> {
    let cache = get_client_cache();
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((ref client, ref mut last_activity)) = *guard {
        *last_activity = Instant::now();
        return Ok(client.clone());
    }
    let new_client = build_client()?;
    *guard = Some((new_client.clone(), Instant::now()));
    Ok(new_client)
}

/// Pre-warms the shared Edge TTS WebSocket connection pool when idle or expired.
/// Idempotent within `WS_IDLE_TTL` so repeated triggers (e.g. live start + danmu
/// monitor start) do not recreate the pool or spawn redundant connections.
pub fn warmup_client() -> Result<()> {
    let cache = get_client_cache();
    let mut guard = cache.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, last_activity)) = *guard {
        if last_activity.elapsed() < WS_IDLE_TTL {
            return Ok(());
        }
    }
    let new_client = build_client()?;
    *guard = Some((new_client, Instant::now()));
    Ok(())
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
        output_format: DEFAULT_OUTPUT_FORMAT_OPUS.to_string(),
        ..defaults
    }
}

struct ByteBufferState {
    queue: VecDeque<u8>,
    eof: bool,
    aborted: bool,
}

#[derive(Clone)]
pub(crate) struct StreamingByteBuffer {
    inner: Arc<(Mutex<ByteBufferState>, Condvar)>,
}

impl StreamingByteBuffer {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new((
                Mutex::new(ByteBufferState {
                    queue: VecDeque::new(),
                    eof: false,
                    aborted: false,
                }),
                Condvar::new(),
            )),
        }
    }

    pub(crate) fn push(&self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let (lock, cv) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|p| p.into_inner());
        if !state.aborted {
            state.queue.extend(bytes);
            cv.notify_all();
        }
    }

    pub(crate) fn finish(&self) {
        let (lock, cv) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|p| p.into_inner());
        state.eof = true;
        cv.notify_all();
    }

    pub(crate) fn abort(&self) {
        let (lock, cv) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|p| p.into_inner());
        state.aborted = true;
        state.queue.clear();
        cv.notify_all();
    }

    pub(crate) fn reader(&self) -> StreamingByteReader {
        StreamingByteReader {
            buffer: self.clone(),
        }
    }
}

pub(crate) struct StreamingByteReader {
    buffer: StreamingByteBuffer,
}

impl Read for StreamingByteReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }

        let (lock, cv) = &*self.buffer.inner;
        let mut state = lock.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            if state.aborted {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "TTS byte stream aborted",
                ));
            }
            if !state.queue.is_empty() {
                let available = state.queue.len().min(buf.len());
                let (first, second) = state.queue.as_slices();
                let first_len = available.min(first.len());
                buf[..first_len].copy_from_slice(&first[..first_len]);
                if available > first_len {
                    let second_len = available - first_len;
                    buf[first_len..available].copy_from_slice(&second[..second_len]);
                }
                state.queue.drain(..available);
                return Ok(available);
            }
            if state.eof {
                return Ok(0);
            }
            state = cv.wait(state).unwrap_or_else(|p| p.into_inner());
        }
    }
}

impl Seek for StreamingByteReader {
    fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "StreamingByteReader does not support seeking",
        ))
    }
}

impl MediaSource for StreamingByteReader {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

fn opus_codec_registry() -> &'static CodecRegistry {
    static REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut codecs = CodecRegistry::new();
        codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        codecs
    })
}

struct WebmOpusDecoder {
    format: Box<dyn FormatReader>,
    track_id: u32,
    decoder: Box<dyn AudioDecoder>,
}

fn open_webm_opus_decoder(
    reader: StreamingByteReader,
) -> std::result::Result<WebmOpusDecoder, SymphoniaError> {
    let mss = MediaSourceStream::new(Box::new(reader), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("webm").mime_type("audio/webm");

    let format = symphonia::default::get_probe().probe(
        &hint,
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or(SymphoniaError::Unsupported("no audio track in WebM stream"))?;
    let track_id = track.id;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or(SymphoniaError::Unsupported(
            "WebM track missing audio codec parameters",
        ))?
        .clone();

    let decoder = opus_codec_registry()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default())?;
    Ok(WebmOpusDecoder {
        format,
        track_id,
        decoder,
    })
}

fn decode_and_stream_pcm(
    reader: StreamingByteReader,
    epoch: u64,
    play_epoch: &'static AtomicU64,
    device_name: String,
    volume: u8,
    playback_started_tx: oneshot::Sender<oneshot::Receiver<()>>,
) -> Result<()> {
    if epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    let WebmOpusDecoder {
        mut format,
        track_id,
        mut decoder,
    } = match open_webm_opus_decoder(reader) {
        Ok(parts) => parts,
        Err(err) => {
            if epoch != play_epoch.load(Ordering::SeqCst) {
                return Ok(());
            }
            return Err(anyhow!("Failed to initialize streaming WebM/Opus decoder: {err}"));
        }
    };

    let mut playback_started_tx = Some(playback_started_tx);
    let mut channels: Option<NonZero<u16>> = None;
    let mut sample_rate: Option<NonZero<u32>> = None;
    let mut prebuffer: Vec<f32> = Vec::new();
    let mut prebuffer_target = 0usize;
    let mut chunk_samples = 0usize;
    let mut pcm_tx: Option<std::sync::mpsc::SyncSender<Vec<f32>>> = None;
    let mut stream_buf: Vec<f32> = Vec::new();
    let mut packet_samples: Vec<f32> = Vec::new();

    loop {
        if epoch != play_epoch.load(Ordering::SeqCst) {
            return Ok(());
        }

        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(err))
                if err.kind() == io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::IoError(_)) if epoch != play_epoch.load(Ordering::SeqCst) => {
                return Ok(());
            }
            Err(err) => return Err(anyhow!("WebM demux error: {err}")),
        };

        if packet.track_id != track_id {
            continue;
        }

        let audio_buf = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(anyhow!("Opus decode error: {err}")),
        };

        if audio_buf.is_empty() {
            continue;
        }

        let ch_count = u16::try_from(audio_buf.spec().channels().count())
            .ok()
            .and_then(NonZero::new)
            .ok_or_else(|| anyhow!("Opus stream reported 0 channels"))?;
        let rate = NonZero::new(audio_buf.spec().rate())
            .ok_or_else(|| anyhow!("Opus stream reported 0 Hz sample rate"))?;

        if channels.is_none() {
            channels = Some(ch_count);
            sample_rate = Some(rate);
            let ch = ch_count.get() as usize;
            // Pre-buffer ~100ms of frame-aligned PCM before starting playback to
            // absorb initial WebSocket jitter without starving the audio thread.
            prebuffer_target = ((rate.get() as usize) / 10).max(1) * ch;
            chunk_samples = 2048 * ch;
            prebuffer.reserve(prebuffer_target);
        }

        audio_buf.copy_to_vec_interleaved(&mut packet_samples);

        if let Some(ref tx) = pcm_tx {
            stream_buf.extend_from_slice(&packet_samples);
            if stream_buf.len() >= chunk_samples {
                let chunk = std::mem::replace(&mut stream_buf, Vec::with_capacity(chunk_samples));
                if tx.send(chunk).is_err() {
                    return Ok(());
                }
            }
        } else {
            prebuffer.extend_from_slice(&packet_samples);
            if prebuffer.len() >= prebuffer_target {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);
                let initial = std::mem::take(&mut prebuffer);
                let (source, done_rx) = PcmStreamSource::new(
                    ch_count,
                    rate,
                    initial,
                    rx,
                    epoch,
                    play_epoch,
                );
                play_pcm_stream(source, epoch, play_epoch, &device_name, volume)?;
                if let Some(started_tx) = playback_started_tx.take() {
                    let _ = started_tx.send(done_rx);
                }
                pcm_tx = Some(tx);
            }
        }
    }

    if epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    if let Some(tx) = pcm_tx {
        if !stream_buf.is_empty() {
            let _ = tx.send(stream_buf);
        }
        drop(tx);
    } else {
        if prebuffer.is_empty() {
            return Err(anyhow!("TTS returned no audio"));
        }
        let ch_count = channels.ok_or_else(|| anyhow!("TTS missing channel count"))?;
        let rate = sample_rate.ok_or_else(|| anyhow!("TTS missing sample rate"))?;
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(1);
        drop(tx);
        let (source, done_rx) =
            PcmStreamSource::new(ch_count, rate, prebuffer, rx, epoch, play_epoch);
        play_pcm_stream(source, epoch, play_epoch, &device_name, volume)?;
        if let Some(started_tx) = playback_started_tx.take() {
            let _ = started_tx.send(done_rx);
        }
    }

    Ok(())
}

pub async fn process_speech_task(
    task: TtsSpeechTask,
    play_epoch: &'static AtomicU64,
) -> Result<()> {
    if task.epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    let client = get_or_create_client()?;
    let options = build_speak_options(&task);

    let mut event_stream = client
        .stream(task.text.clone(), options)
        .await
        .map_err(|e| anyhow!("TTS synthesis stream error: {e}"))?;

    if task.epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    let byte_buf = StreamingByteBuffer::new();
    let reader = byte_buf.reader();
    let (playback_started_tx, playback_started_rx) = oneshot::channel();

    let device_name = task.device.clone();
    let volume = task.volume;
    let epoch = task.epoch;

    let decoder_handle = tokio::task::spawn_blocking(move || {
        decode_and_stream_pcm(
            reader,
            epoch,
            play_epoch,
            device_name,
            volume,
            playback_started_tx,
        )
    });

    let mut stream_err: Option<anyhow::Error> = None;
    let mut aborted = false;

    loop {
        tokio::select! {
            _ = crate::wait_for_epoch_change(epoch) => {
                aborted = true;
                byte_buf.abort();
                break;
            }
            next_event = event_stream.next() => {
                match next_event {
                    Some(Ok(SynthesisEvent::Audio(chunk))) => {
                        if !chunk.is_empty() {
                            byte_buf.push(&chunk);
                        }
                    }
                    Some(Ok(SynthesisEvent::Boundary(_))) => {}
                    Some(Err(err)) => {
                        stream_err = Some(anyhow!("TTS synthesis error: {err}"));
                        byte_buf.finish();
                        break;
                    }
                    None => {
                        byte_buf.finish();
                        break;
                    }
                }
            }
        }
    }

    if aborted {
        let _ = decoder_handle.await;
        return Ok(());
    }

    let playback_done = async {
        if let Ok(done_rx) = playback_started_rx.await {
            let _ = done_rx.await;
        }
    };
    tokio::pin!(playback_done);

    tokio::select! {
        _ = crate::wait_for_epoch_change(epoch) => {
            byte_buf.abort();
            let _ = decoder_handle.await;
            return Ok(());
        }
        _ = &mut playback_done => {}
    }

    let decode_res = decoder_handle
        .await
        .map_err(|e| anyhow!("TTS decoder task panicked: {e}"))?;

    if let Some(err) = stream_err {
        return Err(err);
    }
    decode_res?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TtsPriority;

    #[test]
    fn build_speak_options_requests_opus_format() {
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
        assert_eq!(options.output_format, DEFAULT_OUTPUT_FORMAT_OPUS);
        assert_eq!(
            options.voice,
            openblive_core::constants::DEFAULT_TTS_VOICE
        );
    }

    #[test]
    fn streaming_byte_buffer_reads_across_chunks_and_eof() {
        let buf = StreamingByteBuffer::new();
        let mut reader = buf.reader();

        let writer = buf.clone();
        let handle = std::thread::spawn(move || {
            writer.push(b"hello ");
            std::thread::sleep(std::time::Duration::from_millis(10));
            writer.push(b"world");
            writer.finish();
        });

        let mut all = Vec::new();
        reader.read_to_end(&mut all).expect("read_to_end should succeed");
        handle.join().unwrap();
        assert_eq!(all, b"hello world");
    }

    #[test]
    fn streaming_byte_buffer_abort_unblocks_reader() {
        let buf = StreamingByteBuffer::new();
        let mut reader = buf.reader();

        let aborter = buf.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(10));
            aborter.abort();
        });

        let mut out = [0u8; 16];
        let err = reader.read(&mut out).expect_err("abort should error");
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        handle.join().unwrap();
    }

    #[tokio::test]
    async fn warmup_client_is_idempotent_and_reused() {
        warmup_client().expect("first warmup should succeed");
        let cached_at_first = {
            let guard = get_client_cache().lock().unwrap();
            guard.as_ref().expect("client should be cached").1
        };

        std::thread::sleep(Duration::from_millis(5));
        warmup_client().expect("second warmup within TTL should be idempotent");
        let cached_at_second = {
            let guard = get_client_cache().lock().unwrap();
            guard.as_ref().expect("client should stay cached").1
        };
        assert_eq!(
            cached_at_first, cached_at_second,
            "idempotent warmup should keep existing client pool without recreating it"
        );

        let _client = get_or_create_client().expect("cached client should be reusable");
    }

    #[tokio::test]
    #[ignore = "hits live Microsoft Edge TTS endpoint over network"]
    async fn live_edge_tts_streams_decodable_webm_opus() {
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
        let mut stream = client
            .stream(task.text, options)
            .await
            .expect("live Edge TTS stream should start");

        let byte_buf = StreamingByteBuffer::new();
        let reader = byte_buf.reader();
        let feeder_buf = byte_buf.clone();
        let feeder = tokio::spawn(async move {
            let mut total_bytes = 0usize;
            while let Some(event) = stream.next().await {
                if let SynthesisEvent::Audio(chunk) = event.expect("stream event should succeed") {
                    total_bytes += chunk.len();
                    feeder_buf.push(&chunk);
                }
            }
            feeder_buf.finish();
            total_bytes
        });

        let (sample_count, channels, sample_rate) = tokio::task::spawn_blocking(move || {
            let WebmOpusDecoder {
                mut format,
                track_id,
                mut decoder,
            } = open_webm_opus_decoder(reader).expect("streaming WebM/Opus decoder should open");

            let mut samples = 0usize;
            let mut ch = 0usize;
            let mut rate = 0u32;
            let mut buf: Vec<f32> = Vec::new();
            loop {
                let packet = match format.next_packet() {
                    Ok(Some(packet)) => packet,
                    Ok(None) => break,
                    Err(SymphoniaError::IoError(err))
                        if err.kind() == io::ErrorKind::UnexpectedEof =>
                    {
                        break;
                    }
                    Err(err) => panic!("WebM demux failed: {err}"),
                };
                if packet.track_id != track_id {
                    continue;
                }
                let audio_buf = match decoder.decode(&packet) {
                    Ok(b) => b,
                    Err(SymphoniaError::DecodeError(_)) => continue,
                    Err(err) => panic!("Opus decode failed: {err}"),
                };
                if !audio_buf.is_empty() {
                    ch = audio_buf.spec().channels().count();
                    rate = audio_buf.spec().rate();
                    audio_buf.copy_to_vec_interleaved(&mut buf);
                    samples += buf.len();
                }
            }
            (samples, ch, rate)
        })
        .await
        .expect("decoder task should join");

        let total_bytes = feeder.await.expect("feeder task should join");
        eprintln!(
            "live WebM/Opus stream: total_bytes={total_bytes}, channels={channels}, sample_rate={sample_rate}, decoded_samples={sample_count}"
        );
        assert!(total_bytes > 0, "streamed audio should not be empty");
        assert!(sample_count > 0, "decoded PCM should contain samples");
        assert!(channels > 0 && sample_rate > 0);
    }
}
