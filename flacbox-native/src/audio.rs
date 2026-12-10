use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};

use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::Serialize;

use crate::bitperfect::{
    list_output_devices, BitPerfectSession, GaplessNext, OutputMode, StreamFormat,
    SymphoniaTrackDecoder,
};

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
    pub channels: Option<u16>,
    pub codec: Option<String>,
    pub codec_name: String,
    pub bitrate_kbps: u32,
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
    prepared_next_path: Option<String>,
    prepared_ready: Arc<Mutex<Option<(String, GaplessNext, StreamFormat)>>>,
    gapless_queued_for: Option<String>,
    gapless_transition: Arc<Mutex<Option<String>>>,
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

enum AudioCmd {
    Open {
        path: String,
        seek_ms: Option<u64>,
        autoplay: bool,
    },
    Toggle,
    Pause,
    Seek(u64),
    SetVolume(f32),
    SetReplayGainMode(bool),
    SetBitPerfect {
        enabled: bool,
        mode: Option<OutputMode>,
    },
    SetDevice(Option<String>),
    PrepareNext(Option<String>),
}

#[derive(Clone)]
pub struct AudioEngine {
    cmd_tx: mpsc::Sender<AudioCmd>,
    snapshot_cache: Arc<Mutex<AudioSnapshot>>,
    gapless_transition: Arc<Mutex<Option<String>>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        #[cfg(target_os = "linux")]
        let default_mode = OutputMode::AlsaDirect;
        #[cfg(windows)]
        let default_mode = OutputMode::WasapiExclusive;
        #[cfg(not(any(target_os = "linux", windows)))]
        let default_mode = OutputMode::Shared;

        let initial_snapshot = AudioSnapshot {
            path: None,
            playing: false,
            position_ms: 0,
            duration_ms: None,
            volume: 0.7,
            error: None,
            ended: false,
            generation: 0,
            device: None,
            replay_gain: None,
            bit_perfect: true,
            output_mode: default_mode,
            sample_rate: None,
            bit_depth: None,
            channels: None,
            codec: None,
            codec_name: String::new(),
            bitrate_kbps: 0,
            underruns: 0,
        };

        let snapshot_cache = Arc::new(Mutex::new(initial_snapshot));
        let gapless_transition = Arc::new(Mutex::new(None));
        let (cmd_tx, cmd_rx) = mpsc::channel::<AudioCmd>();
        let cache_bg = Arc::clone(&snapshot_cache);
        let gapless_bg = Arc::clone(&gapless_transition);

        std::thread::Builder::new()
            .name("flacbox-audio-worker".to_string())
            .spawn(move || {
                let mut inner = Inner {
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
                    output_mode: default_mode,
                    prepared_next_path: None,
                    prepared_ready: Arc::new(Mutex::new(None)),
                    gapless_queued_for: None,
                    gapless_transition: gapless_bg,
                };

                let mut last_pub: Option<(u64, u64, bool, bool, u32, u32)> = None;
                loop {
                    let recv_res = if inner.playing {
                        cmd_rx.recv_timeout(Duration::from_millis(25))
                    } else {
                        cmd_rx
                            .recv()
                            .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                    };
                    let mut had_cmd = false;
                    match recv_res {
                        Ok(first_cmd) => {
                            had_cmd = true;
                            let mut pending = vec![first_cmd];
                            while let Ok(more) = cmd_rx.try_recv() {
                                pending.push(more);
                            }
                            let last_open_idx = pending
                                .iter()
                                .rposition(|c| matches!(c, AudioCmd::Open { .. }));
                            for (idx, cmd) in pending.into_iter().enumerate() {
                                if matches!(cmd, AudioCmd::Open { .. })
                                    && last_open_idx.is_some_and(|last| idx < last)
                                {
                                    continue;
                                }
                                Self::handle_cmd(&mut inner, cmd, &cache_bg);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    let snap = Self::snapshot_locked(&mut inner);
                    let key = (
                        snap.generation,
                        snap.position_ms,
                        snap.playing,
                        snap.ended,
                        snap.volume.to_bits(),
                        snap.bitrate_kbps,
                    );
                    if had_cmd || last_pub.as_ref() != Some(&key) {
                        last_pub = Some(key);
                        if let Ok(mut guard) = cache_bg.lock() {
                            *guard = snap;
                        }
                    }
                }
            })
            .expect("failed to spawn audio worker thread");

        Self {
            cmd_tx,
            snapshot_cache,
            gapless_transition,
        }
    }

    pub fn list_devices() -> Result<Vec<String>, String> {
        Ok(list_output_devices())
    }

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
        if inner.gapless_queued_for != inner.prepared_next_path {
            if let Some(target) = inner.prepared_next_path.as_deref() {
                let ready = inner
                    .prepared_ready
                    .lock()
                    .ok()
                    .and_then(|mut g| {
                        if g.as_ref().is_some_and(|(p, _, _)| p == target) {
                            g.take()
                        } else {
                            None
                        }
                    });
                if let Some((path, next, fmt)) = ready {
                    if let Some(session) = &inner.session {
                        if session.matches_hardware(
                            fmt,
                            inner.output_mode,
                            inner.device_name.as_deref(),
                        ) {
                            session.queue_gapless(next);
                            inner.gapless_queued_for = Some(path);
                        }
                    }
                }
            }
        }
        if let Some(session) = inner.session.as_mut() {
            if let Some(boundary) = session.take_gapless_if_reached() {
                let new_path = boundary.path.to_string_lossy().to_string();
                inner.path = Some(boundary.path);
                inner.duration_ms = boundary.duration_ms;
                inner.replay_gain = ReplayGain::from_file(&new_path);
                inner.prepared_next_path = None;
                inner.gapless_queued_for = None;
                if let Ok(mut g) = inner.gapless_transition.lock() {
                    *g = Some(new_path);
                }
            }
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
        let (sample_rate, bit_depth, channels, underruns, bitrate_kbps) = match &inner.session {
            Some(s) => (
                Some(s.format.sample_rate),
                Some(s.format.bits_per_sample),
                Some(s.format.channels),
                s.underruns(),
                s.atomics
                    .bitrate_kbps
                    .load(std::sync::atomic::Ordering::Relaxed),
            ),
            None => (None, None, None, 0, 0),
        };
        let codec = inner.path.as_ref().and_then(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
        });
        let codec_name = codec.clone().unwrap_or_default();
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
            channels,
            codec,
            codec_name,
            bitrate_kbps,
            underruns,
        }
    }

    fn publish_snapshot(inner: &mut Inner, cache: &Arc<Mutex<AudioSnapshot>>) {
        let snap = Self::snapshot_locked(inner);
        if let Ok(mut guard) = cache.lock() {
            *guard = snap;
        }
    }

    fn handle_cmd(inner: &mut Inner, cmd: AudioCmd, cache: &Arc<Mutex<AudioSnapshot>>) {
        match cmd {
            AudioCmd::Open {
                path,
                seek_ms,
                autoplay,
            } => Self::open_on_worker(inner, path, seek_ms, autoplay, cache),
            AudioCmd::Toggle => {
                Self::sync_position(inner);
                if inner.ended {
                    if let Some(p) = inner.path.as_ref().map(|p| p.to_string_lossy().to_string()) {
                        Self::open_on_worker(inner, p, Some(0), true, cache);
                        return;
                    }
                }
                let next_playing = !inner.playing;
                if let Some(session) = &inner.session {
                    session.set_playing(next_playing);
                    inner.playing = next_playing;
                    if next_playing {
                        inner.ended = false;
                    }
                }
            }
            AudioCmd::Pause => {
                Self::sync_position(inner);
                if let Some(session) = &inner.session {
                    session.set_playing(false);
                }
                inner.playing = false;
            }
            AudioCmd::Seek(position_ms) => {
                Self::sync_position(inner);
                let target = inner
                    .duration_ms
                    .map(|d| position_ms.min(d))
                    .unwrap_or(position_ms);
                if let Some(session) = &inner.session {
                    if let Ok(landed) = session.seek_ms(target) {
                        inner.position_ms = landed;
                        inner.ended = false;
                        return;
                    }
                }
                if let Some(p) = inner.path.as_ref().map(|p| p.to_string_lossy().to_string()) {
                    let was_playing = inner.playing;
                    Self::open_on_worker(inner, p, Some(target), was_playing, cache);
                }
            }
            AudioCmd::SetVolume(volume) => {
                inner.volume = volume.clamp(0.0, 1.0);
                let gain = Self::sink_volume(inner);
                if let Some(session) = &inner.session {
                    session.set_gain(gain);
                }
            }
            AudioCmd::SetReplayGainMode(use_album) => {
                inner.use_album_gain = use_album;
                let gain = Self::sink_volume(inner);
                if let Some(session) = &inner.session {
                    session.set_gain(gain);
                }
            }
            AudioCmd::SetBitPerfect { enabled, mode } => {
                Self::sync_position(inner);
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
                    session.set_gain(Self::sink_volume(inner));
                }
                if let Some(p) = inner.path.as_ref().map(|p| p.to_string_lossy().to_string()) {
                    let pos = inner.position_ms;
                    let was_playing = inner.playing;
                    Self::open_on_worker(inner, p, Some(pos), was_playing, cache);
                }
            }
            AudioCmd::SetDevice(name) => {
                Self::sync_position(inner);
                let path = inner.path.as_ref().map(|p| p.to_string_lossy().to_string());
                let was_playing = inner.playing;
                let pos = inner.position_ms;
                inner.session.take().map(|old| std::thread::spawn(move || drop(old)));
                inner.device_name = name;
                inner.playing = false;
                inner.ended = false;
                Self::publish_snapshot(inner, cache);
                if let Some(p) = path {
                    Self::open_on_worker(inner, p, Some(pos), was_playing, cache);
                }
            }
            AudioCmd::PrepareNext(next_opt) => {
                match next_opt {
                    None => {
                        inner.prepared_next_path = None;
                        inner.gapless_queued_for = None;
                        if let Ok(mut g) = inner.prepared_ready.lock() {
                            *g = None;
                        }
                        if let Some(session) = &inner.session {
                            session.clear_gapless();
                        }
                    }
                    Some(next_path) => {
                        if inner.prepared_next_path.as_deref() == Some(next_path.as_str()) {
                            return;
                        }
                        inner.prepared_next_path = Some(next_path.clone());
                        inner.gapless_queued_for = None;
                        if let Ok(mut g) = inner.prepared_ready.lock() {
                            *g = None;
                        }
                        let ready_slot = Arc::clone(&inner.prepared_ready);
                        std::thread::Builder::new()
                            .name("flacbox-predecode".to_string())
                            .spawn(move || {
                                let pb = PathBuf::from(&next_path);
                                let Ok(mut decoder) = SymphoniaTrackDecoder::open(&pb) else {
                                    return;
                                };
                                let fmt = decoder.spec();
                                let duration_ms = decoder.duration_ms();
                                let target_samples =
                                    ((fmt.sample_rate as usize) * (fmt.channels as usize) / 4)
                                        .max(8192);
                                let mut predecoded = Vec::with_capacity(target_samples);
                                let mut pkt = Vec::with_capacity(4096);
                                while predecoded.len() < target_samples {
                                    pkt.clear();
                                    match decoder.decode_next_f32(&mut pkt) {
                                        Ok(true) => predecoded.extend_from_slice(&pkt),
                                        _ => break,
                                    }
                                }
                                if let Ok(mut g) = ready_slot.lock() {
                                    *g = Some((
                                        next_path,
                                        GaplessNext {
                                            path: pb,
                                            decoder,
                                            predecoded,
                                            duration_ms,
                                        },
                                        fmt,
                                    ));
                                }
                            })
                            .ok();
                    }
                }
            }
        }
    }

    fn open_on_worker(
        inner: &mut Inner,
        path: String,
        seek_ms: Option<u64>,
        autoplay: bool,
        cache: &Arc<Mutex<AudioSnapshot>>,
    ) {
        let path_buf = PathBuf::from(&path);
        let seek = seek_ms.unwrap_or(0);
        inner.generation += 1;
        inner.prepared_next_path = None;
        inner.gapless_queued_for = None;
        if let Ok(mut g) = inner.prepared_ready.lock() {
            *g = None;
        }
        if let Ok(mut g) = inner.gapless_transition.lock() {
            *g = None;
        }
        if let Some(old) = inner.session.take() {
            std::thread::spawn(move || drop(old));
        }
        inner.path = Some(path_buf.clone());
        inner.duration_ms = None;
        inner.position_ms = seek;
        inner.playing = autoplay;
        inner.error = None;
        inner.ended = false;
        inner.replay_gain = ReplayGain::from_file(&path);
        let gain = Self::sink_volume(inner);
        let bit_perfect = inner.bit_perfect;
        let output_mode = inner.output_mode;
        let device_name = inner.device_name.clone();
        Self::publish_snapshot(inner, cache);

        match BitPerfectSession::start(
            path_buf,
            seek,
            autoplay,
            gain,
            bit_perfect,
            output_mode,
            device_name,
        ) {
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
        Self::publish_snapshot(inner, cache);
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.snapshot_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn open(
        &self,
        path: String,
        seek_ms: Option<u64>,
        autoplay: bool,
    ) -> Result<AudioSnapshot, String> {
        let _ = self.cmd_tx.send(AudioCmd::Open {
            path,
            seek_ms,
            autoplay,
        });
        Ok(self.snapshot())
    }

    pub fn toggle(&self) -> AudioSnapshot {
        let _ = self.cmd_tx.send(AudioCmd::Toggle);
        self.snapshot()
    }

    #[allow(dead_code)]
    pub fn pause(&self) -> AudioSnapshot {
        let _ = self.cmd_tx.send(AudioCmd::Pause);
        self.snapshot()
    }

    pub fn seek(&self, position_ms: u64) -> Result<AudioSnapshot, String> {
        let _ = self.cmd_tx.send(AudioCmd::Seek(position_ms));
        Ok(self.snapshot())
    }

    pub fn set_volume(&self, volume: f32) -> AudioSnapshot {
        let _ = self.cmd_tx.send(AudioCmd::SetVolume(volume));
        self.snapshot()
    }

    pub fn set_replay_gain_mode(&self, use_album: bool) -> AudioSnapshot {
        let _ = self.cmd_tx.send(AudioCmd::SetReplayGainMode(use_album));
        self.snapshot()
    }

    pub fn set_bit_perfect(
        &self,
        enabled: bool,
        mode: Option<OutputMode>,
    ) -> Result<AudioSnapshot, String> {
        let _ = self.cmd_tx.send(AudioCmd::SetBitPerfect { enabled, mode });
        Ok(self.snapshot())
    }

    pub fn set_device(&self, name: Option<String>) -> Result<AudioSnapshot, String> {
        let _ = self.cmd_tx.send(AudioCmd::SetDevice(name));
        Ok(self.snapshot())
    }

    pub fn prepare_next(&self, path: Option<String>) {
        let _ = self.cmd_tx.send(AudioCmd::PrepareNext(path));
    }

    pub fn take_gapless_transition(&self) -> Option<String> {
        self.gapless_transition
            .lock()
            .ok()
            .and_then(|mut g| g.take())
    }
}
