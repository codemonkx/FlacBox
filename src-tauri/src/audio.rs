use std::{
    fs::File,
    io::BufReader,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rodio::{
    cpal::traits::{DeviceTrait, HostTrait},
    Decoder, OutputStream, OutputStreamHandle, Sink, Source,
};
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
            None => OutputStream::try_default()
                .map_err(|e| format!("audio output unavailable: {e}"))?,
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
        if inner.playing {
            if let Some(tick) = inner.last_tick {
                let elapsed = tick.elapsed().as_millis() as u64;
                inner.position_ms = inner.position_ms.saturating_add(elapsed);
                inner.last_tick = Some(Instant::now());
            }
        }

        let ended_by_sink = inner.sink.as_ref().is_some_and(|sink| sink.empty());
        if let Some(dur) = inner.duration_ms {
            if inner.playing && (inner.position_ms >= dur || ended_by_sink) {
                inner.position_ms = dur;
                inner.playing = false;
                inner.last_tick = None;
                inner.ended = true;
            } else if !inner.playing && ended_by_sink && inner.position_ms > 0 && !inner.ended {
                // Keep position near end for paused-near-end cases; ended is explicit.
                inner.position_ms = inner.position_ms.min(dur);
            }
        }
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
        }
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        Self::snapshot_locked(&mut inner)
    }

    pub fn open(&self, path: String, seek_ms: Option<u64>, autoplay: bool) -> Result<AudioSnapshot, String> {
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
            Self::ensure_stream(&mut inner)?;
            (inner.generation, inner.volume)
        };

        let engine = self.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<Option<u64>, String> {
                let file = File::open(&path_buf).map_err(|e| format!("failed to open file: {e}"))?;
                let decoder = Decoder::new(BufReader::new(file))
                    .map_err(|e| format!("unsupported or corrupt audio: {e}"))?;
                let duration_ms = decoder.total_duration().map(|d| d.as_millis() as u64);
                let source = decoder.skip_duration(Duration::from_millis(seek));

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
                let sink = Sink::try_new(handle).map_err(|e| format!("failed to create sink: {e}"))?;
                sink.set_volume(volume);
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
        let (path, was_playing) = {
            let inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            (inner.path.as_ref().map(|p| p.to_string_lossy().to_string()), inner.playing)
        };
        let Some(path) = path else {
            return Err("no track loaded".to_string());
        };
        self.open(path, Some(position_ms), was_playing)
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
