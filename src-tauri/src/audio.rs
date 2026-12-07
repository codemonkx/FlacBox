use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::Serialize;

use crate::bitperfect::{list_output_devices, BitPerfectSession, OutputMode};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSnapshot {
    pub path: Option<String>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub volume: f32,
    pub error: Option<String>,
    pub ended: bool,
    pub generation: u64,
    pub device: Option<String>,
    pub replay_gain: Option<ReplayGain>,
    pub bit_perfect: bool,
    pub output_mode: OutputMode,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u16>,
    pub underruns: u64,
}

struct Inner {
    session: Option<BitPerfectSession>,
    path: Option<PathBuf>,
    duration_ms: Option<u64>,
    position_ms: u64,
    playing: bool,
    volume: f32,
    error: Option<String>,
    generation: u64,
    ended: bool,
    device_name: Option<String>,
    replay_gain: Option<ReplayGain>,
    use_album_gain: bool,
    bit_perfect: bool,
    output_mode: OutputMode,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayGain {
    pub track_gain: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain: Option<f32>,
    pub album_peak: Option<f32>,
}

impl ReplayGain {
    pub fn from_file(path: &str) -> Option<Self> {
        let parse_options = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
        let tagged = Probe::open(path).ok()?.options(parse_options).read().ok()?;
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;

        let track_gain = tag
            .get_items(&ItemKey::ReplayGainTrackGain)
            .next()
            .and_then(|item| item.value().text())
            .and_then(|s| s.trim().parse::<f32>().ok());
        let track_peak = tag
            .get_items(&ItemKey::ReplayGainTrackPeak)
            .next()
            .and_then(|item| item.value().text())
            .and_then(|s| s.trim().parse::<f32>().ok());
        let album_gain = tag
            .get_items(&ItemKey::ReplayGainAlbumGain)
            .next()
            .and_then(|item| item.value().text())
            .and_then(|s| s.trim().parse::<f32>().ok());
        let album_peak = tag
            .get_items(&ItemKey::ReplayGainAlbumPeak)
            .next()
            .and_then(|item| item.value().text())
            .and_then(|s| s.trim().parse::<f32>().ok());

        Some(Self {
            track_gain,
            track_peak,
            album_gain,
            album_peak,
        })
    }

    pub fn effective_gain(&self, use_album: bool) -> f32 {
        if use_album {
            self.album_gain.or(self.track_gain).unwrap_or(0.0)
        } else {
            self.track_gain.unwrap_or(0.0)
        }
    }

    #[allow(dead_code)]
    pub fn effective_peak(&self, use_album: bool) -> f32 {
        if use_album {
            self.album_peak.or(self.track_peak).unwrap_or(1.0)
        } else {
            self.track_peak.unwrap_or(1.0)
        }
    }
}

#[derive(Clone)]
pub struct AudioEngine {
    inner: Arc<Mutex<Inner>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                session: None,
                path: None,
                duration_ms: None,
                position_ms: 0,
                playing: false,
                volume: 0.7,
                error: None,
                generation: 0,
                ended: false,
                device_name: None,
                replay_gain: None,
                use_album_gain: false,
                bit_perfect: true,
                #[cfg(target_os = "linux")]
                output_mode: OutputMode::AlsaDirect,
                #[cfg(windows)]
                output_mode: OutputMode::WasapiExclusive,
                #[cfg(not(any(target_os = "linux", windows)))]
                output_mode: OutputMode::Shared,
            })),
        }
    }

    pub fn list_devices() -> Result<Vec<String>, String> {
        Ok(list_output_devices())
    }

    /// Volume the session should output: unity (1.0) in Bit-Perfect mode,
    /// otherwise slider volume combined with ReplayGain.
    fn sink_volume(inner: &Inner) -> f32 {
        if inner.bit_perfect {
            return 1.0;
        }
        let gain = inner
            .replay_gain
            .as_ref()
            .map(|rg| 10f32.powf(rg.effective_gain(inner.use_album_gain) / 20.0))
            .unwrap_or(1.0);
        (inner.volume * gain).max(0.0)
    }

    fn sync_position(inner: &mut Inner) {
        if let Some(session) = &inner.session {
            inner.position_ms = session.position_ms();
            if session.is_ended() {
                inner.playing = false;
                inner.ended = true;
                if let Some(dur) = inner.duration_ms {
                    inner.position_ms = dur;
                }
            }
        }
    }

    fn snapshot_locked(inner: &mut Inner) -> AudioSnapshot {
        Self::sync_position(inner);
        let (sample_rate, bit_depth, underruns) = match &inner.session {
            Some(s) => (
                Some(s.format.sample_rate),
                Some(s.format.bits_per_sample),
                s.underruns(),
            ),
            None => (None, None, 0),
        };
        AudioSnapshot {
            path: inner.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            playing: inner.playing,
            position_ms: inner.position_ms,
            duration_ms: inner.duration_ms,
            volume: inner.volume,
            error: inner.error.clone(),
            ended: inner.ended,
            generation: inner.generation,
            device: inner.device_name.clone(),
            replay_gain: inner.replay_gain,
            bit_perfect: inner.bit_perfect,
            output_mode: inner.output_mode,
            sample_rate,
            bit_depth,
            underruns,
        }
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::snapshot_locked(&mut inner)
    }

    pub fn open(
        &self,
        path: String,
        seek_ms: Option<u64>,
        autoplay: bool,
    ) -> Result<AudioSnapshot, String> {
        let path_buf = PathBuf::from(&path);
        let seek = seek_ms.unwrap_or(0);
        let (generation, gain, bit_perfect, output_mode, device_name) = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            inner.generation += 1;
            inner.session = None;
            inner.path = Some(path_buf.clone());
            inner.duration_ms = None;
            inner.position_ms = seek;
            inner.playing = autoplay;
            inner.error = None;
            inner.ended = false;
            inner.replay_gain = ReplayGain::from_file(&path);
            (
                inner.generation,
                Self::sink_volume(&inner),
                inner.bit_perfect,
                inner.output_mode,
                inner.device_name.clone(),
            )
        };

        let engine = self.clone();
        std::thread::spawn(move || {
            let started = BitPerfectSession::start(
                path_buf,
                seek,
                autoplay,
                gain,
                bit_perfect,
                output_mode,
                device_name,
            );
            let mut inner = engine.inner.lock().unwrap_or_else(|p| p.into_inner());
            if inner.generation != generation {
                return;
            }
            match started {
                Ok(session) => {
                    inner.duration_ms = session.duration_ms;
                    inner.position_ms = session.position_ms();
                    inner.playing = autoplay;
                    inner.error = None;
                    inner.ended = false;
                    inner.session = Some(session);
                }
                Err(err) => {
                    inner.playing = false;
                    inner.error = Some(err);
                }
            }
        });

        Ok(self.snapshot())
    }

    pub fn toggle(&self) -> AudioSnapshot {
        let restart_path = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            Self::sync_position(&mut inner);
            if inner.ended {
                inner.path.as_ref().map(|p| p.to_string_lossy().to_string())
            } else {
                None
            }
        };

        if let Some(path) = restart_path {
            if let Ok(snapshot) = self.open(path, Some(0), true) {
                return snapshot;
            }
        }

        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        let next_playing = !inner.playing;
        if let Some(session) = &inner.session {
            session.set_playing(next_playing);
            inner.playing = next_playing;
            if next_playing {
                inner.ended = false;
            }
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn pause(&self) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        if let Some(session) = &inner.session {
            session.set_playing(false);
        }
        inner.playing = false;
        Self::snapshot_locked(&mut inner)
    }

    pub fn seek(&self, position_ms: u64) -> Result<AudioSnapshot, String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        let target = inner
            .duration_ms
            .map(|d| position_ms.min(d))
            .unwrap_or(position_ms);

        if let Some(session) = &inner.session {
            if let Ok(landed) = session.seek_ms(target) {
                inner.position_ms = landed;
                inner.ended = false;
                let _ = Instant::now();
                return Ok(Self::snapshot_locked(&mut inner));
            }
        }

        let (path, was_playing) = (
            inner.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            inner.playing,
        );
        drop(inner);
        let Some(path) = path else {
            return Err("no track loaded".to_string());
        };
        self.open(path, Some(target), was_playing)
    }

    pub fn set_volume(&self, volume: f32) -> AudioSnapshot {
        let volume = volume.clamp(0.0, 1.0);
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.volume = volume;
        let gain = Self::sink_volume(&inner);
        if let Some(session) = &inner.session {
            session.set_gain(gain);
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn set_replay_gain_mode(&self, use_album: bool) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.use_album_gain = use_album;
        let gain = Self::sink_volume(&inner);
        if let Some(session) = &inner.session {
            session.set_gain(gain);
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn set_bit_perfect(
        &self,
        enabled: bool,
        mode: Option<OutputMode>,
    ) -> Result<AudioSnapshot, String> {
        let (path, was_playing, position_ms) = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            Self::sync_position(&mut inner);
            inner.bit_perfect = enabled;
            if let Some(m) = mode {
                inner.output_mode = m;
            } else if enabled && inner.output_mode == OutputMode::Shared {
                #[cfg(target_os = "linux")]
                {
                    inner.output_mode = OutputMode::PipeWireRateMatched;
                }
                #[cfg(windows)]
                {
                    inner.output_mode = OutputMode::WasapiExclusive;
                }
            } else if !enabled {
                inner.output_mode = OutputMode::Shared;
            }
            if let Some(session) = &inner.session {
                session.set_bit_perfect(enabled);
                session.set_gain(Self::sink_volume(&inner));
            }
            (
                inner.path.as_ref().map(|p| p.to_string_lossy().to_string()),
                inner.playing,
                inner.position_ms,
            )
        };

        match path {
            Some(path) => self.open(path, Some(position_ms), was_playing),
            None => Ok(self.snapshot()),
        }
    }

    /// Switch output device. An already-loaded track is reopened on the new
    /// device at the same position so playback can continue seamlessly.
    pub fn set_device(&self, name: Option<String>) -> Result<AudioSnapshot, String> {
        let (path, was_playing, position_ms) = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            Self::sync_position(&mut inner);
            (
                inner.path.as_ref().map(|p| p.to_string_lossy().to_string()),
                inner.playing,
                inner.position_ms,
            )
        };

        {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            inner.session = None;
            inner.device_name = name;
            inner.playing = false;
            inner.ended = false;
        }

        match path {
            Some(path) => self.open(path, Some(position_ms), was_playing),
            None => Ok(self.snapshot()),
        }
    }
}
