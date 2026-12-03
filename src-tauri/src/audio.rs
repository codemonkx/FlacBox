use std::{
    fs::File,
    io::{BufReader, Seek, SeekFrom},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rodio::{
    cpal::traits::{DeviceTrait, HostTrait},
    Decoder, OutputStream, OutputStreamHandle, Sink, Source,
};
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
        let tagged = Probe::open(path).ok()?.read().ok()?;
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

    fn sync_position(inner: &mut Inner) {
        if let Some(sink) = &inner.sink {
            // Prefer the sink's own clock when available; fall back to wall time.
            let sink_pos = sink.get_pos().as_millis() as u64;
            if inner.playing || sink_pos > 0 {
                inner.position_ms = sink_pos;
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
            if inner.playing && (inner.position_ms >= dur || ended_by_sink) {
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

        let (generation, _volume) = {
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
            inner.error = None;
            inner.ended = false;
            inner.replay_gain = ReplayGain::from_file(&path);
            Self::ensure_stream(&mut inner)?;
            (inner.generation, inner.volume)
        };

        let engine = self.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<Option<u64>, String> {
                let mut file =
                    File::open(&path_buf).map_err(|e| format!("failed to open file: {e}"))?;
                
                // Get file size and duration for seek calculation
                let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
                let duration_ms = if seek > 0 && file_size > 0 {
                    // We need to create a temporary decoder to get duration
                    let temp_file = File::open(&path_buf).map_err(|e| format!("failed to open file: {e}"))?;
                    let temp_decoder = Decoder::new(BufReader::new(temp_file))
                        .map_err(|e| format!("unsupported or corrupt audio: {e}"))?;
                    temp_decoder.total_duration().map(|d| d.as_millis() as u64)
                } else {
                    // Create decoder once and get duration
                    let decoder = Decoder::new(BufReader::new(file.try_clone().map_err(|e| format!("failed to clone file: {e}"))?))
                        .map_err(|e| format!("unsupported or corrupt audio: {e}"))?;
                    let dur = decoder.total_duration().map(|d| d.as_millis() as u64);
                    // Recreate decoder after getting duration
                    let _ = file.seek(SeekFrom::Start(0));
                    dur
                };
                
                // If seeking, calculate byte offset and seek the file BEFORE creating decoder
                if seek > 0 && seek < duration_ms.unwrap_or(u64::MAX) && file_size > 0 {
                    if let Some(dur) = duration_ms {
                        if dur > 0 {
                            let seek_ratio = seek as f64 / dur as f64;
                            let byte_offset = (file_size as f64 * seek_ratio) as u64;
                            file.seek(SeekFrom::Start(byte_offset))
                                .map_err(|e| format!("failed to seek file: {e}"))?;
                        }
                    }
                }
                
                // Create decoder from (possibly seeked) file
                let decoder = Decoder::new(BufReader::new(file))
                    .map_err(|e| format!("unsupported or corrupt audio: {e}"))?;
                let source = decoder.convert_samples::<f32>();
                
                let mut inner = engine.inner.lock().unwrap_or_else(|p| p.into_inner());
                if inner.generation != generation {
                    return Ok(duration_ms);
                }
                Self::ensure_stream(&mut inner)?;
                let volume = inner.volume;
                let handle = inner
                    .handle
                    .as_ref()
                    .ok_or_else(|| "audio output unavailable".to_string())?;
                let sink =
                    Sink::try_new(handle).map_err(|e| format!("failed to create sink: {e}"))?;
                sink.append(source);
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
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::sync_position(&mut inner);
        let should_resume = if let Some(sink) = &inner.sink {
            if inner.playing {
                sink.pause();
                inner.playing = false;
                inner.last_tick = None;
                None
            } else {
                Some(inner.ended)
            }
        } else {
            None
        };

        if let Some(was_ended) = should_resume {
            if was_ended {
                if let Some(dur) = inner.duration_ms {
                    inner.position_ms = inner.position_ms.min(dur);
                }
                inner.ended = false;
            }
            if let Some(sink) = &inner.sink {
                sink.play();
            }
            inner.playing = true;
            inner.last_tick = Some(Instant::now());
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
                if inner.playing {
                    inner.last_tick = Some(Instant::now());
                }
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
        // Pass seek=0 to avoid decoder seek panic, then seek on sink after creation
        self.open(path, Some(0), was_playing).and_then(|snap| {
            if snap.generation > 0 {
                // Seek on the sink after it's created and playing
                let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
                if inner.generation == snap.generation && inner.sink.is_some() {
                    let target = inner.duration_ms.map(|d| position_ms.min(d)).unwrap_or(position_ms);
                    let _ = inner.sink.as_ref().map(|sink| sink.try_seek(Duration::from_millis(target)));
                }
            }
            Ok(snap)
        })
    }

    pub fn set_volume(&self, volume: f32) -> AudioSnapshot {
        let volume = volume.clamp(0.0, 1.0);
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.volume = volume;
        if let Some(sink) = &inner.sink {
            sink.set_volume(volume);
        }
        Self::snapshot_locked(&mut inner)
    }

    pub fn set_replay_gain_mode(&self, use_album: bool) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.use_album_gain = use_album;
        if let (Some(sink), Some(rg)) = (&inner.sink, &inner.replay_gain) {
            let gain_db = rg.effective_gain(use_album);
            let linear_gain = 10f32.powf(gain_db / 20.0);
            sink.set_volume(inner.volume * linear_gain);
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
