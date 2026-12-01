use std::collections::HashMap;
use std::sync::Arc;

use crate::flv::extract_mp3_from_flv;
use crate::swf_sfx::{extract_sounds_from_swf, SoundClip};

/// Dual-channel audio engine (independent BGM + SFX volumes, mute toggle).
///
/// Uses `rodio` (`cpal` / WASAPI on Windows, CoreAudio on macOS, optional ALSA on Linux).
pub struct AudioEngine {
    pub bgm_volume: f32,
    pub sfx_volume: f32,
    pub muted: bool,
    current_bgm_id: Option<String>,
    sfx_bank: HashMap<String, Arc<SoundClip>>,
    #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
    _stream: Option<rodio::OutputStream>,
    #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
    stream_handle: Option<rodio::OutputStreamHandle>,
    #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
    bgm_sink: Option<rodio::Sink>,
}

impl AudioEngine {
    pub fn new(bgm_volume: f32, sfx_volume: f32, muted: bool) -> Self {
        #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
        let (stream, handle) = match rodio::OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(e) => {
                tracing::warn!("Audio output unavailable: {e}");
                (None, None)
            }
        };

        Self {
            bgm_volume: bgm_volume.clamp(0.0, 1.0),
            sfx_volume: sfx_volume.clamp(0.0, 1.0),
            muted,
            current_bgm_id: None,
            sfx_bank: HashMap::new(),
            #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
            _stream: stream,
            #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
            stream_handle: handle,
            #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
            bgm_sink: None,
        }
    }

    pub fn current_bgm(&self) -> Option<&str> {
        self.current_bgm_id.as_deref()
    }

    pub fn sfx_count(&self) -> usize {
        self.sfx_bank.len()
    }

    /// Loads all `DefineSound` clips from `audio.swf` into memory.
    pub fn load_sfx_swf(&mut self, swf_bytes: &[u8]) -> usize {
        let clips = extract_sounds_from_swf(swf_bytes);
        let count = clips.len();
        for (name, clip) in clips {
            self.sfx_bank.insert(name, Arc::new(clip));
        }
        tracing::info!("Loaded {count} SFX clips from SWF");
        count
    }

    pub fn apply_volumes(&mut self) {
        #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
        if let Some(sink) = &self.bgm_sink {
            sink.set_volume(if self.muted { 0.0 } else { self.bgm_volume });
        }
    }

    /// Plays a looping BGM track from raw `.flv` (or raw `.mp3`) bytes.
    pub fn play_bgm_flv(&mut self, track_id: &str, raw_bytes: &[u8]) {
        self.current_bgm_id = Some(track_id.to_string());
        let mp3 = extract_mp3_from_flv(raw_bytes).unwrap_or_else(|| raw_bytes.to_vec());

        #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
        {
            use rodio::Source;
            self.bgm_sink = None;
            if let Some(handle) = &self.stream_handle {
                if let Ok(sink) = rodio::Sink::try_new(handle) {
                    let cursor = std::io::Cursor::new(mp3);
                    if let Ok(decoder) = rodio::Decoder::new(cursor) {
                        sink.set_volume(if self.muted { 0.0 } else { self.bgm_volume });
                        sink.append(decoder.repeat_infinite());
                        self.bgm_sink = Some(sink);
                    }
                }
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", feature = "audio-output")))]
        let _ = mp3;
    }

    /// Plays a one-shot sound effect by symbol name (e.g. `"Sound114"` or `"114"`).
    pub fn play_sfx(&self, id_or_name: &str) {
        if self.muted || self.sfx_volume <= 0.001 || id_or_name.is_empty() {
            return;
        }
        let clip = self.sfx_bank.get(id_or_name).or_else(|| {
            let formatted = if id_or_name.starts_with("Sound") {
                id_or_name.to_string()
            } else if let Ok(n) = id_or_name.parse::<u32>() {
                format!("Sound{n:03}")
            } else {
                format!("Sound{id_or_name}")
            };
            self.sfx_bank.get(&formatted)
        });
        let Some(clip) = clip else {
            return;
        };

        #[cfg(any(target_os = "windows", target_os = "macos", feature = "audio-output"))]
        if let Some(handle) = &self.stream_handle {
            if let Ok(sink) = rodio::Sink::try_new(handle) {
                sink.set_volume(self.sfx_volume);
                match clip.as_ref() {
                    SoundClip::Mp3(bytes) => {
                        if let Ok(dec) = rodio::Decoder::new(std::io::Cursor::new(bytes.clone())) {
                            sink.append(dec);
                            sink.detach();
                        }
                    }
                    SoundClip::Pcm {
                        samples,
                        channels,
                        sample_rate,
                    } => {
                        let buf = rodio::buffer::SamplesBuffer::new(
                            *channels,
                            *sample_rate,
                            samples.clone(),
                        );
                        sink.append(buf);
                        sink.detach();
                    }
                }
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", feature = "audio-output")))]
        let _ = clip;
    }
}
