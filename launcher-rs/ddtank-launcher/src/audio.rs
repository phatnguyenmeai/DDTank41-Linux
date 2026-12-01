use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, swf,
};
use ruffle_core::impl_audio_mixer_backend;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Minimum delay between automatic audio device recovery attempts so unplugged setups
/// don't spin trying to open a non-existent device every frame.
const REBUILD_COOLDOWN: Duration = Duration::from_secs(2);

struct ActiveStream {
    #[expect(dead_code)]
    device: cpal::Device,
    config: cpal::StreamConfig,
    stream: cpal::Stream,
}

/// Drop-in replacement for `ruffle_frontend_utils::backends::audio::CpalAudioBackend` that:
/// - Never panics in `play()` / `pause()` if a Windows WASAPI/Bluetooth device disconnects.
/// - Detects stream errors (headphone unplug, Bluetooth switch, OS sleep/wake) and
///   automatically rebuilds the `cpal::Stream` on the current default output device while
///   preserving `AudioMixer` state and volume.
/// - Supports on-demand manual audio reset from the launcher toolbar.
pub struct ResilientAudioBackend {
    mixer: AudioMixer,
    channels: u8,
    sample_rate: u32,
    active: Option<ActiveStream>,
    playing: bool,
    needs_rebuild: Arc<AtomicBool>,
    last_rebuild_attempt: Instant,
}

impl ResilientAudioBackend {
    pub fn new() -> Self {
        let needs_rebuild = Arc::new(AtomicBool::new(false));
        let (channels, sample_rate) = probe_default_audio_format().unwrap_or((2, 48_000));
        let mixer = AudioMixer::new(channels, sample_rate);

        let active = match open_output_stream(&mixer, channels, sample_rate, needs_rebuild.clone()) {
            Ok(stream) => Some(stream),
            Err(err) => {
                tracing::warn!("Audio device unavailable at startup ({err}); running muted until device is ready");
                needs_rebuild.store(true, Ordering::Relaxed);
                None
            }
        };

        Self {
            mixer,
            channels,
            sample_rate,
            active,
            playing: true,
            needs_rebuild,
            last_rebuild_attempt: Instant::now(),
        }
    }

    /// Cheap per-frame check called from the event loop: if `cpal` reported a device disconnect
    /// (e.g., headphone/Bluetooth switch), rebuild the stream after a short cooldown.
    pub fn maybe_recover(&mut self) {
        if !self.needs_rebuild.load(Ordering::Relaxed) {
            return;
        }
        if self.last_rebuild_attempt.elapsed() < REBUILD_COOLDOWN {
            return;
        }
        self.force_rebuild();
    }

    /// Tears down any stale output stream and opens a fresh stream on the OS default output device.
    pub fn force_rebuild(&mut self) -> bool {
        self.last_rebuild_attempt = Instant::now();
        self.needs_rebuild.store(false, Ordering::Relaxed);
        self.active = None;

        match open_output_stream(
            &self.mixer,
            self.channels,
            self.sample_rate,
            self.needs_rebuild.clone(),
        ) {
            Ok(active) => {
                if !self.playing {
                    let _ = active.stream.pause();
                }
                tracing::info!(
                    "Audio output stream active ({} ch @ {} Hz)",
                    active.config.channels,
                    active.config.sample_rate.0
                );
                self.active = Some(active);
                true
            }
            Err(err) => {
                tracing::warn!("Audio recovery failed (will retry when device is available): {err}");
                self.needs_rebuild.store(true, Ordering::Relaxed);
                false
            }
        }
    }
}

impl AudioBackend for ResilientAudioBackend {
    impl_audio_mixer_backend!(mixer);

    fn play(&mut self) {
        self.playing = true;
        if let Some(active) = &self.active {
            if let Err(err) = active.stream.play() {
                tracing::warn!("CPAL stream.play() failed (scheduling audio recovery): {err}");
                self.needs_rebuild.store(true, Ordering::Relaxed);
            }
        } else {
            self.needs_rebuild.store(true, Ordering::Relaxed);
        }
    }

    fn pause(&mut self) {
        self.playing = false;
        if let Some(active) = &self.active {
            if let Err(err) = active.stream.pause() {
                tracing::warn!("CPAL stream.pause() failed (scheduling audio recovery): {err}");
                self.needs_rebuild.store(true, Ordering::Relaxed);
            }
        }
    }
}

fn probe_default_audio_format() -> Option<(u8, u32)> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let cfg = device.default_output_config().ok()?;
    Some((cfg.channels() as u8, cfg.sample_rate().0))
}

fn open_output_stream(
    mixer: &AudioMixer,
    preferred_channels: u8,
    preferred_rate: u32,
    needs_rebuild: Arc<AtomicBool>,
) -> anyhow::Result<ActiveStream> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("No default audio output device"))?;

    // Try matching the mixer's existing (channels, sample_rate) first so hotplugging
    // onto another device preserves pitch & playback speed.
    let (sample_format, stream_config) = select_stream_config(&device, preferred_channels, preferred_rate)?;

    let proxy = mixer.proxy();
    let rebuild_flag = needs_rebuild;
    let error_handler = move |err: cpal::StreamError| {
        tracing::warn!("Audio stream error ({err}); flagging for automatic recovery");
        rebuild_flag.store(true, Ordering::Relaxed);
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &stream_config,
            move |buffer, _| proxy.mix::<f32>(buffer),
            error_handler,
            None,
        )?,
        SampleFormat::I16 => device.build_output_stream(
            &stream_config,
            move |buffer, _| proxy.mix::<i16>(buffer),
            error_handler,
            None,
        )?,
        SampleFormat::U16 => device.build_output_stream(
            &stream_config,
            move |buffer: &mut [u16], _| {
                proxy.mix::<i16>(bytemuck::cast_slice_mut(buffer));
                for s in buffer.iter_mut() {
                    *s = (*s).wrapping_add(32768);
                }
            },
            error_handler,
            None,
        )?,
        other => anyhow::bail!("Unsupported audio sample format: {other:?}"),
    };

    stream.play()?;

    Ok(ActiveStream {
        device,
        config: stream_config,
        stream,
    })
}

fn select_stream_config(
    device: &cpal::Device,
    preferred_channels: u8,
    preferred_rate: u32,
) -> anyhow::Result<(SampleFormat, cpal::StreamConfig)> {
    if let Ok(mut ranges) = device.supported_output_configs() {
        let rate = cpal::SampleRate(preferred_rate);
        if let Some(matched) = ranges.find(|r| {
            r.channels() == preferred_channels as u16
                && r.min_sample_rate() <= rate
                && r.max_sample_rate() >= rate
                && matches!(
                    r.sample_format(),
                    SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16
                )
        }) {
            let fmt = matched.sample_format();
            let cfg: cpal::StreamConfig = matched.with_sample_rate(rate).into();
            return Ok((fmt, cfg));
        }
    }

    let default_cfg = device.default_output_config()?;
    Ok((default_cfg.sample_format(), default_cfg.into()))
}
