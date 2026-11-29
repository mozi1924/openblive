use anyhow::{anyhow, Result};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::source::SeekError;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::oneshot;

/// Non-blocking streaming PCM audio source fed by an async/background decoder.
///
/// Rodio invokes [`Iterator::next`] on the OS real-time audio thread, so this
/// source never blocks waiting on network or decoder I/O; if the decoder falls
/// temporarily behind, it outputs silence (`0.0`) until the next chunk arrives.
pub struct PcmStreamSource {
    channels: ChannelCount,
    sample_rate: SampleRate,
    current: Vec<f32>,
    offset: usize,
    rx: Receiver<Vec<f32>>,
    epoch: u64,
    play_epoch: &'static AtomicU64,
    done_tx: Option<oneshot::Sender<()>>,
}

impl PcmStreamSource {
    pub fn new(
        channels: ChannelCount,
        sample_rate: SampleRate,
        initial_samples: Vec<f32>,
        rx: Receiver<Vec<f32>>,
        epoch: u64,
        play_epoch: &'static AtomicU64,
    ) -> (Self, oneshot::Receiver<()>) {
        let (done_tx, done_rx) = oneshot::channel();
        (
            Self {
                channels,
                sample_rate,
                current: initial_samples,
                offset: 0,
                rx,
                epoch,
                play_epoch,
                done_tx: Some(done_tx),
            },
            done_rx,
        )
    }

    fn finish(&mut self) {
        if let Some(tx) = self.done_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Iterator for PcmStreamSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.epoch != self.play_epoch.load(Ordering::Relaxed) {
            self.finish();
            return None;
        }

        while self.offset >= self.current.len() {
            match self.rx.try_recv() {
                Ok(chunk) => {
                    if !chunk.is_empty() {
                        self.current = chunk;
                        self.offset = 0;
                        break;
                    }
                }
                Err(TryRecvError::Empty) => return Some(0.0),
                Err(TryRecvError::Disconnected) => {
                    self.finish();
                    return None;
                }
            }
        }

        let sample = self.current[self.offset];
        self.offset += 1;
        Some(sample)
    }
}

impl Source for PcmStreamSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }

    fn try_seek(&mut self, _pos: Duration) -> std::result::Result<(), SeekError> {
        Err(SeekError::NotSupported {
            underlying_source: std::any::type_name::<Self>(),
        })
    }
}

impl Drop for PcmStreamSource {
    fn drop(&mut self) {
        self.finish();
    }
}

struct AudioSession {
    // The stream must outlive the Player; dropping it stops playback immediately.
    _stream: MixerDeviceSink,
    sink: Arc<Player>,
    device_name: String,
}

enum PlayerCommand {
    PlayStream {
        source: PcmStreamSource,
        device_name: String,
        volume: f32,
        response: Sender<Result<()>>,
    },
    Stop,
}

static PLAYER_COMMANDS: OnceLock<Sender<PlayerCommand>> = OnceLock::new();

fn player_commands() -> &'static Sender<PlayerCommand> {
    PLAYER_COMMANDS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<PlayerCommand>();
        std::thread::Builder::new()
            .name("tts-audio-output".to_string())
            .spawn(move || {
                // CoreAudio's OutputStream is deliberately !Send on macOS, so
                // this thread owns it for its complete lifetime.
                let mut session: Option<AudioSession> = None;
                while let Ok(command) = rx.recv() {
                    match command {
                        PlayerCommand::Stop => {
                            if let Some(active) = session.take() {
                                active.sink.stop();
                            }
                        }
                        PlayerCommand::PlayStream {
                            source,
                            device_name,
                            volume,
                            response,
                        } => {
                            let result = (|| -> Result<()> {
                                if session
                                    .as_ref()
                                    .map(|active| active.device_name != device_name)
                                    .unwrap_or(true)
                                {
                                    // Device changes cannot migrate queued audio.
                                    if let Some(active) = session.take() {
                                        active.sink.stop();
                                    }
                                    session = Some(open_session(&device_name)?);
                                }
                                session
                                    .as_ref()
                                    .expect("audio session was created above")
                                    .sink
                                    .append(source.amplify(volume));
                                Ok(())
                            })();
                            let _ = response.send(result);
                        }
                    }
                }
            })
            .expect("failed to start TTS audio output thread");
        tx
    })
}

pub fn stop_current_sink() {
    let _ = player_commands().send(PlayerCommand::Stop);
}

fn open_session(device_name: &str) -> Result<AudioSession> {
    let host = rodio::cpal::default_host();
    let mut selected_device = None;

    if !device_name.is_empty() && device_name != "default" {
        if let Ok(output_devices) = host.output_devices() {
            for dev in output_devices {
                if let Ok(desc) = dev.description() {
                    if desc.name() == device_name {
                        selected_device = Some(dev);
                        break;
                    }
                }
            }
        }
    }

    let mut stream = match selected_device {
        Some(dev) => DeviceSinkBuilder::from_device(dev)
            .and_then(|builder| builder.open_stream())
            .or_else(|_| DeviceSinkBuilder::open_default_sink())
            .map_err(|e| anyhow!("Failed to open audio output stream: {e}"))?,
        None => DeviceSinkBuilder::open_default_sink()
            .map_err(|e| anyhow!("Failed to open default audio output stream: {e}"))?,
    };
    stream.log_on_drop(false);
    let sink = Arc::new(Player::connect_new(stream.mixer()));

    Ok(AudioSession {
        _stream: stream,
        sink,
        device_name: device_name.to_string(),
    })
}

/// Opens the audio output and appends a non-blocking streaming PCM source.
/// Playback completion is signaled through the `oneshot::Receiver` returned by
/// [`PcmStreamSource::new`], so this function returns as soon as the source is
/// queued on the mixer.
pub fn play_pcm_stream(
    source: PcmStreamSource,
    epoch: u64,
    play_epoch: &AtomicU64,
    device_name: &str,
    volume_pct: u8,
) -> Result<()> {
    // A stop may have been requested while synthesis was starting.
    if epoch != play_epoch.load(Ordering::SeqCst) {
        return Ok(());
    }

    let volume = (volume_pct.min(100) as f32) / 100.0;
    let (response_tx, response_rx) = mpsc::channel();
    player_commands()
        .send(PlayerCommand::PlayStream {
            source,
            device_name: device_name.to_string(),
            volume,
            response: response_tx,
        })
        .map_err(|_| anyhow!("TTS audio output thread has stopped"))?;
    response_rx
        .recv()
        .map_err(|_| anyhow!("TTS audio output thread did not respond"))??;

    Ok(())
}

pub fn list_audio_output_devices() -> Vec<String> {
    let host = rodio::cpal::default_host();
    let mut devices = vec!["default".to_string()];
    if let Ok(output_devices) = host.output_devices() {
        for dev in output_devices {
            if let Ok(desc) = dev.description() {
                let name = desc.name().to_string();
                if !devices.contains(&name) {
                    devices.push(name);
                }
            }
        }
    }
    devices
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZero;

    fn mono_24k() -> (ChannelCount, SampleRate) {
        (
            NonZero::new(1).expect("non-zero channels"),
            NonZero::new(24_000).expect("non-zero sample rate"),
        )
    }

    #[test]
    fn pcm_stream_source_plays_chunks_and_notifies_on_eof() {
        static EPOCH: AtomicU64 = AtomicU64::new(7);
        let (channels, sample_rate) = mono_24k();
        let (tx, rx) = mpsc::channel();
        let (mut source, mut done_rx) =
            PcmStreamSource::new(channels, sample_rate, vec![0.1, 0.2], rx, 7, &EPOCH);

        tx.send(vec![0.3, 0.4]).unwrap();
        drop(tx);

        let collected: Vec<f32> = source.by_ref().collect();
        assert_eq!(collected, vec![0.1, 0.2, 0.3, 0.4]);
        assert!(done_rx.try_recv().is_ok());
    }

    #[test]
    fn pcm_stream_source_outputs_silence_when_empty_then_resumes() {
        static EPOCH: AtomicU64 = AtomicU64::new(1);
        let (channels, sample_rate) = mono_24k();
        let (tx, rx) = mpsc::channel();
        let (mut source, _done_rx) =
            PcmStreamSource::new(channels, sample_rate, vec![0.5], rx, 1, &EPOCH);

        assert_eq!(source.next(), Some(0.5));
        assert_eq!(source.next(), Some(0.0));

        tx.send(vec![0.75]).unwrap();
        assert_eq!(source.next(), Some(0.75));
    }

    #[test]
    fn pcm_stream_source_stops_on_epoch_change_and_drop() {
        static EPOCH: AtomicU64 = AtomicU64::new(10);
        let (channels, sample_rate) = mono_24k();
        let (_tx1, rx1) = mpsc::channel();
        let (mut source1, mut done_rx1) =
            PcmStreamSource::new(channels, sample_rate, vec![0.1, 0.2], rx1, 10, &EPOCH);

        assert_eq!(source1.next(), Some(0.1));
        EPOCH.store(11, Ordering::SeqCst);
        assert_eq!(source1.next(), None);
        assert!(done_rx1.try_recv().is_ok());

        let (_tx2, rx2) = mpsc::channel();
        let (source2, mut done_rx2) =
            PcmStreamSource::new(channels, sample_rate, vec![0.1], rx2, 11, &EPOCH);
        assert!(done_rx2.try_recv().is_err());
        drop(source2);
        assert!(done_rx2.try_recv().is_ok());
    }
}
