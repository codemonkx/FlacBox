use std::{
    fs::File,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rodio::{
    cpal::traits::{DeviceTrait, HostTrait},
    Decoder, OutputStream, OutputStreamHandle, Sink, Source,
};
use crate::symphonia_source::SymphoniaSource;
use lofty::config::{ParseOptions, ParsingMode};
use lofty::probe::Probe;
use lofty::file::TaggedFileExt;
use lofty::tag::ItemKey;
use serde::Serialize;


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
}

struct Inner {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    path: Option<PathBuf>,
    duration_ms: Option<u64>,
    position_ms: u64,
    last_tick: Option<Instant>,
    ignore_sink_pos_until: Option<Instant>,
    playing: bool,
    volume: f32,
    error: Option<String>,
    generation: u64,
    ended: bool,
    device_name: Option<String>,
    replay_gain: Option<ReplayGain>,
    use_album_gain: bool,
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

// rodio::OutputStream is !Send on some platforms; access is serialized through Mutex.
unsafe impl Send for Inner {}

#[derive(Clone)]
pub struct AudioEngine {
    inner: Arc<Mutex<Inner>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                _stream: None,
                handle: None,
                sink: None,
                path: None,
                duration_ms: None,
                position_ms: 0,
                last_tick: None,
                ignore_sink_pos_until: None,
                playing: false,
                volume: 0.7,
                error: None,
                generation: 0,
                ended: false,
                device_name: None,
                replay_gain: None,
                use_album_gain: false,
            })),
        }
    }

    fn ensure_stream(inner: &mut Inner) -> Result<(), String> {
        if inner.handle.is_some() {
            return Ok(());
        }
        let (stream, handle) = match inner.device_name.clone() {
            Some(name) => {
                let host = rodio::cpal::default_host();
                let chosen = host.output_devices().ok().and_then(|devices| {
                    devices.into_iter().find(|device| {
                        device
                            .name()
                            .map(|candidate| candidate == name)
                            .unwrap_or(false)
                    })
                });
                match chosen {
                    Some(device) => OutputStream::try_from_device(&device)
                        .map_err(|e| format!("audio output unavailable ({name}): {e}"))?,
                    None => OutputStream::try_default()
                        .map_err(|e| format!("audio output unavailable: {e}"))?,
                }
            }
            None => {
                OutputStream::try_default().map_err(|e| format!("audio output unavailable: {e}"))?
            }
        };
        inner._stream = Some(stream);
        inner.handle = Some(handle);
        Ok(())
    }

    pub fn list_devices() -> Result<Vec<String>, String> {
        let host = rodio::cpal::default_host();
        let devices = host
            .output_devices()
            .map_err(|e| format!("cannot enumerate audio devices: {e}"))?;
        let mut names = Vec::new();
        for device in devices {
            if let Ok(name) = device.name() {
                if !name.trim().is_empty() && !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Ok(names)
    }

    /// Volume the sink should output: the user's slider combined with the
    /// track's (or album's) ReplayGain factor. Returning 1.0 when a file has no
    /// gain tags keeps untagged music at the plain slider volume.
    fn sink_volume(inner: &Inner) -> f32 {
        let gain = inner
            .replay_gain
            .as_ref()
            .map(|rg| 10f32.powf(rg.effective_gain(inner.use_album_gain) / 20.0))
            .unwrap_or(1.0);
        (inner.volume * gain).max(0.0)
    }

    fn sync_position(inner: &mut Inner) {
        let in_seek_grace = inner
            .ignore_sink_pos_until
            .is_some_and(|until| Instant::now() < until);
        if let Some(sink) = &inner.sink {
            if in_seek_grace {
                if inner.playing {
                    if let Some(tick) = inner.last_tick {
                        let elapsed = tick.elapsed().as_millis() as u64;
                        inner.position_ms = inner.position_ms.saturating_add(elapsed);
                    }
                }
            } else {
                inner.ignore_sink_pos_until = None;
                let sink_pos = sink.get_pos().as_millis() as u64;
                let sink_active = !sink.is_paused() && !sink.empty();
                if sink_pos > 0 {
                    inner.position_ms = sink_pos;
                } else if inner.playing && sink_active {
                    if let Some(tick) = inner.last_tick {
                        let elapsed = tick.elapsed().as_millis() as u64;
                        inner.position_ms = inner.position_ms.saturating_add(elapsed);
                    }
                }
                if sink_active {
                    inner.playing = true;
                }
            }
        } else if inner.playing {
            if let Some(tick) = inner.last_tick {
                let elapsed = tick.elapsed().as_millis() as u64;
                inner.position_ms = inner.position_ms.saturating_add(elapsed);
            }
        }
        if inner.playing {
            inner.last_tick = Some(Instant::now());
        }

        let ended_by_sink = inner.sink.as_ref().is_some_and(|sink| sink.empty());
        if let Some(dur) = inner.duration_ms {
            if !in_seek_grace && inner.playing && (inner.position_ms >= dur || ended_by_sink) {
                inner.position_ms = dur;
                inner.playing = false;
                inner.last_tick = None;
                inner.ended = true;
            } else if !inner.playing && ended_by_sink && inner.position_ms > 0 && !inner.ended {
                inner.position_ms = inner.position_ms.min(dur);
            }
        }
    }

    #[allow(dead_code)]
    pub fn default_device_name() -> Option<String> {
        let host = rodio::cpal::default_host();
        host.default_output_device().and_then(|d| d.name().ok())
    }

    fn snapshot_locked(inner: &mut Inner) -> AudioSnapshot {
        Self::sync_position(inner);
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
        if !path_buf.exists() {
            return Err("file not found".to_string());
        }
        let seek = seek_ms.unwrap_or(0);

        let generation = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(sink) = inner.sink.take() {
                sink.stop();
            }
            inner.generation = inner.generation.wrapping_add(1);
            inner.path = Some(path_buf.clone());
            inner.position_ms = seek;
            inner.duration_ms = None;
            inner.playing = false;
            inner.last_tick = None;
            inner.ignore_sink_pos_until = if seek > 0 {
                Some(Instant::now() + Duration::from_millis(400))
            } else {
                None
            };
            inner.error = None;
            inner.ended = false;
            inner.replay_gain = ReplayGain::from_file(&path);
            Self::ensure_stream(&mut inner)?;
            inner.generation
        };

        let engine = self.clone();
        let seek_after_open = seek; // Store seek position for after sink creation
        std::thread::spawn(move || {
            let result = (|| -> Result<Option<u64>, String> {
                // Debug: log file path and extension
                eprintln!("[AudioEngine] Attempting to open: {}", path_buf.display());
                let ext = path_buf.extension().and_then(|s| s.to_str()).unwrap_or("");
                eprintln!("[AudioEngine] File extension: {}", ext);
                
                // Always create decoder at position 0 to avoid symphonia initialization seek panic
                // Seeking will be handled by sink.try_seek after decoder creation
                
                // Use SymphoniaSource across all formats so accurate seeking works
                // uniformly for FLAC, MP3, M4A, ALAC, AAC, OGG, WAV, and AIFF;
                // fall back to rodio::Decoder only if SymphoniaSource cannot probe.
                let (duration_ms, source): (Option<u64>, Box<dyn Source<Item = f32> + Send>) =
                    match SymphoniaSource::new_with_extension(&path_buf, ext) {
                        Ok(symphonia_source) => {
                            let duration_ms =
                                symphonia_source.total_duration().map(|d| d.as_millis() as u64);
                            let source = symphonia_source.convert_samples::<f32>();
                            (duration_ms, Box::new(source))
                        }
                        Err(_) => {
                            let file = File::open(&path_buf)
                                .map_err(|e| format!("failed to open file: {e}"))?;
                            let decoder = Decoder::new(file).map_err(|e| {
                                eprintln!("[AudioEngine] Decoder error: {}", e);
                                format!("unsupported or corrupt audio: {e}")
                            })?;
                            let duration_ms =
                                decoder.total_duration().map(|d| d.as_millis() as u64);
                            let source = decoder.convert_samples::<f32>();
                            (duration_ms, Box::new(source))
                        }
                    };
                
                let mut inner = engine.inner.lock().unwrap_or_else(|p| p.into_inner());
                if inner.generation != generation {
                    return Ok(duration_ms);
                }
                Self::ensure_stream(&mut inner)?;
                let handle = inner
                    .handle
                    .as_ref()
                    .ok_or_else(|| "audio output unavailable".to_string())?;
                let sink =
                    Sink::try_new(handle).map_err(|e| format!("failed to create sink: {e}"))?;
                // Apply volume + ReplayGain before the first sample is appended;
                // otherwise a new track briefly blasts at the sink's default 100%.
                sink.set_volume(Self::sink_volume(&inner));
                sink.append(source);
                // Seek on the sink after creation if a seek position was requested
                if seek_after_open > 0 {
                    if let Some(dur) = duration_ms {
                        if dur > 0 {
                            let target = seek_after_open.min(dur);
                            let _ = sink.try_seek(Duration::from_millis(target));
                        }
                    }
                }
                if autoplay {
                    sink.play();
                } else {
                    sink.pause();
                }
                if let Some(old) = inner.sink.replace(sink) {
                    old.stop();
                }
                inner.duration_ms = duration_ms;
                inner.playing = autoplay;
                inner.last_tick = if autoplay { Some(Instant::now()) } else { None };
                if seek_after_open > 0 {
                    inner.position_ms = duration_ms.map(|d| seek_after_open.min(d)).unwrap_or(seek_after_open);
                    inner.ignore_sink_pos_until = Some(Instant::now() + Duration::from_millis(400));
                }
                inner.error = None;
                inner.ended = false;
                Ok(duration_ms)
            })();

            if let Err(err) = result {
                let mut inner = engine.inner.lock().unwrap_or_else(|p| p.into_inner());
                if inner.generation == generation {
                    inner.playing = false;
                    inner.last_tick = None;
                    inner.error = Some(err);
                }
            }
        });

        Ok(self.snapshot())
    }

    pub fn toggle(&self) -> AudioSnapshot {
        // A finished track leaves the sink empty, so resuming it would play
        // nothing. Reopen the current file from the beginning instead.
        let restart_path = {
            let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            Self::sync_position(&mut inner);
            let at_end = inner.ended
                || inner
                    .sink
                    .as_ref()
                    .is_some_and(|sink| sink.empty());
            if at_end {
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
        if inner.playing {
            if let Some(sink) = &inner.sink {
                sink.pause();
            }
            inner.playing = false;
            inner.last_tick = None;
        } else {
            if let Some(dur) = inner.duration_ms {
                inner.position_ms = inner.position_ms.min(dur);
            }
            if let Some(sink) = &inner.sink {
                sink.play();
                inner.playing = true;
                inner.ended = false;
                inner.last_tick = Some(Instant::now());
            }
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn pause(&self) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        if let Some(sink) = &inner.sink {
            sink.pause();
        }
        inner.playing = false;
        inner.last_tick = None;
        Self::snapshot_locked(&mut inner)
    }

    pub fn seek(&self, position_ms: u64) -> Result<AudioSnapshot, String> {
        // Fast path: seek in-place when the sink supports it.
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        let target = inner
            .duration_ms
            .map(|d| position_ms.min(d))
            .unwrap_or(position_ms);
        let has_path = inner.path.is_some();
        let try_in_place = inner.sink.is_some() && has_path;
        if try_in_place {
            let seek_ok = inner
                .sink
                .as_ref()
                .and_then(|sink| sink.try_seek(Duration::from_millis(target)).ok())
                .is_some();
            if seek_ok {
                inner.position_ms = target;
                inner.ended = false;
                inner.ignore_sink_pos_until = Some(Instant::now() + Duration::from_millis(350));
                inner.last_tick = if inner.playing { Some(Instant::now()) } else { None };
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
        // Pass seek position to open; it will seek on sink after creation
        self.open(path, Some(target), was_playing)
    }

    pub fn set_volume(&self, volume: f32) -> AudioSnapshot {
        let volume = volume.clamp(0.0, 1.0);
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.volume = volume;
        if let Some(sink) = &inner.sink {
            sink.set_volume(Self::sink_volume(&inner));
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn set_replay_gain_mode(&self, use_album: bool) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.use_album_gain = use_album;
        if let Some(sink) = &inner.sink {
            sink.set_volume(Self::sink_volume(&inner));
        }
        Self::snapshot_locked(&mut inner)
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
            if let Some(sink) = inner.sink.take() {
                sink.stop();
            }
            inner.sink = None;
            inner._stream = None;
            inner.handle = None;
            inner.device_name = name;
            inner.playing = false;
            inner.last_tick = None;
            inner.ended = false;
        }

        match path {
            Some(path) => self.open(path, Some(position_ms), was_playing),
            None => Ok(self.snapshot()),
        }
    }
}
