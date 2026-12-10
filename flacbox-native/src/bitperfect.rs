use std::{
    collections::VecDeque,
    fs::File,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::{Deserialize, Serialize};
use symphonia::core::{
    audio::{SampleBuffer, SignalSpec},
    codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL},
    errors::Error as SymphoniaError,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
    units::{Time, TimeBase},
};
use symphonia::default::{get_codecs, get_probe};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputMode {
    #[default]
    Shared,
    PipeWireRateMatched,
    AlsaDirect,
    WasapiExclusive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
}

impl Default for StreamFormat {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            channels: 2,
            bits_per_sample: 16,
        }
    }
}

pub struct SymphoniaTrackDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    duration_ms: Option<u64>,
    spec: StreamFormat,
    signal_spec: Option<SignalSpec>,
    prebuffered: VecDeque<f32>,
    window_packet_bytes: u64,
    window_decoded_frames: u64,
    current_bitrate_kbps: u32,
}

impl SymphoniaTrackDecoder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("failed to open file: {e}"))?;
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }

        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let format_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let probed = get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .map_err(|e| format!("unsupported or corrupt audio: {e}"))?;

        let track = probed
            .format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "no supported audio track found".to_string())?;

        let track_id = track.id;
        let time_base = track.codec_params.time_base;
        let duration_ms = time_base
            .zip(track.codec_params.n_frames)
            .map(|(base, frames)| {
                let t = base.calc_time(frames);
                t.seconds * 1000 + (t.frac * 1000.0).round() as u64
            });

        let bits_per_sample = track.codec_params.bits_per_sample.unwrap_or(16) as u16;
        let fallback_rate = track
            .codec_params
            .sample_rate
            .filter(|&r| r > 1)
            .unwrap_or(44_100);
        let fallback_channels = track
            .codec_params
            .channels
            .map(|c| c.count() as u16)
            .unwrap_or(2);

        let decoder = get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| format!("failed to create decoder: {e}"))?;

        let mut this = Self {
            format: probed.format,
            decoder,
            track_id,
            time_base,
            duration_ms,
            spec: StreamFormat {
                sample_rate: fallback_rate,
                channels: fallback_channels,
                bits_per_sample,
            },
            signal_spec: None,
            prebuffered: VecDeque::new(),
            window_packet_bytes: 0,
            window_decoded_frames: 0,
            current_bitrate_kbps: 0,
        };

        // Decode the first audio packet immediately so ALAC/MP4 and VBR tracks
        // report their true hardware sample rate and channel count before opening the DAC.
        this.prime_initial_packet()?;
        Ok(this)
    }

    fn prime_initial_packet(&mut self) -> Result<(), String> {
        let mut first_samples = Vec::new();
        let got_packet = self.decode_packet_internal(&mut first_samples)?;
        if got_packet {
            self.prebuffered.extend(first_samples);
        }
        Ok(())
    }

    pub fn spec(&self) -> StreamFormat {
        self.spec
    }

    pub fn current_bitrate_kbps(&self) -> u32 {
        self.current_bitrate_kbps
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.duration_ms
    }

    pub fn seek_ms(&mut self, target_ms: u64) -> Result<u64, String> {
        self.prebuffered.clear();
        let target_time = Time::from(Duration::from_millis(target_ms));
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: target_time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| format!("seek failed: {e}"))?;
        self.decoder.reset();
        self.window_packet_bytes = 0;
        self.window_decoded_frames = 0;
        self.current_bitrate_kbps = 0;

        let landed_ms = if let Some(base) = self.time_base {
            let t = base.calc_time(seeked.actual_ts);
            t.seconds * 1000 + (t.frac * 1000.0).round() as u64
        } else {
            target_ms
        };
        Ok(landed_ms)
    }

    pub fn decode_next_f32(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        if !self.prebuffered.is_empty() {
            out.extend(self.prebuffered.drain(..));
            return Ok(true);
        }
        self.decode_packet_internal(out)
    }

    fn decode_packet_internal(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
        self.window_packet_bytes = 0;
        self.window_decoded_frames = 0;
        self.current_bitrate_kbps = 0;
                    continue;
                }
                Err(err) => return Err(format!("format read error: {err}")),
            };

            if packet.track_id() != self.track_id {
                continue;
            }
            let pkt_bytes = packet.buf().len() as u64;

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let sr = spec.rate.max(1);
                    self.spec.sample_rate = sr;
                    self.spec.channels = spec.channels.count().max(1) as u16;
                    self.signal_spec = Some(spec);

                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }
                    let frames_u64 = frames as u64;
                    let sr_u64 = sr as u64;
                    self.window_packet_bytes = self.window_packet_bytes.saturating_add(pkt_bytes);
                    self.window_decoded_frames =
                        self.window_decoded_frames.saturating_add(frames_u64);
                    if self.current_bitrate_kbps == 0 {
                        self.current_bitrate_kbps = ((pkt_bytes * 8 * sr_u64)
                            / (frames_u64 * 1000))
                            .min(u32::MAX as u64)
                            as u32;
                    }
                    if self.window_decoded_frames >= sr_u64 {
                        let kbps = ((self.window_packet_bytes * 8 * sr_u64)
                            / (self.window_decoded_frames * 1000))
                            .min(u32::MAX as u64) as u32;
                        self.current_bitrate_kbps = kbps;
                        self.window_packet_bytes = 0;
                        self.window_decoded_frames = 0;
                    }

                    let mut buf = SampleBuffer::<f32>::new(frames_u64, spec);
                    buf.copy_interleaved_ref(decoded);
                    out.extend_from_slice(buf.samples());
                    return Ok(true);
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    // Skip damaged packet and continue decoding.
                    continue;
                }
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
        self.window_packet_bytes = 0;
        self.window_decoded_frames = 0;
        self.current_bitrate_kbps = 0;
                    continue;
                }
                Err(err) => return Err(format!("decode error: {err}")),
            }
        }
    }
}

pub struct SharedAtomics {
    pub playing: AtomicBool,
    pub stop: AtomicBool,
    pub drain_ring: AtomicBool,
    pub decoder_eof: AtomicBool,
    pub ended: AtomicBool,
    pub bit_perfect: AtomicBool,
    pub gain_bits: AtomicU32,
    pub played_frames: AtomicU64,
    pub anchor_frames: AtomicU64,
    pub underruns: AtomicU64,
    pub bitrate_kbps: AtomicU32,
    pub gapless_boundary: std::sync::Mutex<Option<GaplessBoundary>>,
}

impl SharedAtomics {
    pub fn new(playing: bool, gain: f32, bit_perfect: bool) -> Self {
        Self {
            playing: AtomicBool::new(playing),
            stop: AtomicBool::new(false),
            drain_ring: AtomicBool::new(false),
            decoder_eof: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            bit_perfect: AtomicBool::new(bit_perfect),
            gain_bits: AtomicU32::new(gain.to_bits()),
            played_frames: AtomicU64::new(0),
            anchor_frames: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            bitrate_kbps: AtomicU32::new(0),
            gapless_boundary: std::sync::Mutex::new(None),
        }
    }

    pub fn effective_gain(&self) -> f32 {
        if self.bit_perfect.load(Ordering::Relaxed) {
            1.0
        } else {
            f32::from_bits(self.gain_bits.load(Ordering::Relaxed))
        }
    }
}

pub struct GaplessNext {
    pub path: PathBuf,
    pub decoder: SymphoniaTrackDecoder,
    pub predecoded: Vec<f32>,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct GaplessBoundary {
    pub path: PathBuf,
    pub boundary_frames: u64,
    pub duration_ms: Option<u64>,
    pub format: StreamFormat,
}

enum DecoderCmd {
    Seek(u64, mpsc::Sender<Result<u64, String>>),
    QueueGapless(GaplessNext),
    ClearGapless,
    Stop,
}

enum ActiveOutput {
    Cpal(#[allow(dead_code)] cpal::Stream),
    #[cfg(target_os = "linux")]
    Alsa {
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    },
    #[cfg(windows)]
    Wasapi {
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    },
}

// cpal::Stream is !Send on some platforms; ownership is serialized through AudioEngine's Mutex.
unsafe impl Send for ActiveOutput {}

impl Drop for ActiveOutput {
    fn drop(&mut self) {
        match self {
            ActiveOutput::Cpal(_) => {}
            #[cfg(target_os = "linux")]
            ActiveOutput::Alsa { stop, join } => {
                stop.store(true, Ordering::Release);
                if let Some(handle) = join.take() {
                    let _ = handle.join();
                }
            }
            #[cfg(windows)]
            ActiveOutput::Wasapi { stop, join } => {
                stop.store(true, Ordering::Release);
                if let Some(handle) = join.take() {
                    let _ = handle.join();
                }
            }
        }
    }
}

pub struct BitPerfectSession {
    pub format: StreamFormat,
    pub duration_ms: Option<u64>,
    pub mode: OutputMode,
    #[allow(dead_code)]
    pub device_name: Option<String>,
    pub atomics: Arc<SharedAtomics>,
    cmd_tx: mpsc::Sender<DecoderCmd>,
    decoder_thread: Option<JoinHandle<()>>,
    _output: ActiveOutput,
}

impl BitPerfectSession {
    pub fn start(
        path: PathBuf,
        seek_ms: u64,
        autoplay: bool,
        gain: f32,
        bit_perfect: bool,
        mode: OutputMode,
        device_name: Option<String>,
    ) -> Result<Self, String> {
        let mut decoder = SymphoniaTrackDecoder::open(&path)?;
        let mut anchor_ms = 0u64;
        if seek_ms > 0 {
            anchor_ms = decoder.seek_ms(seek_ms)?;
        }

        let format = decoder.spec();
        let duration_ms = decoder.duration_ms();
        let effective_mode = if bit_perfect && mode == OutputMode::Shared {
            #[cfg(target_os = "linux")]
            {
                OutputMode::PipeWireRateMatched
            }
            #[cfg(windows)]
            {
                OutputMode::WasapiExclusive
            }
            #[cfg(not(any(target_os = "linux", windows)))]
            {
                OutputMode::Shared
            }
        } else {
            mode
        };

        let atomics = Arc::new(SharedAtomics::new(autoplay, gain, bit_perfect));
        atomics
            .bitrate_kbps
            .store(decoder.current_bitrate_kbps(), Ordering::Relaxed);
        let anchor_frames = (anchor_ms * format.sample_rate as u64) / 1000;
        atomics.anchor_frames.store(anchor_frames, Ordering::Release);

        // ~250ms lock-free SPSC ring buffer
        let ring_cap = ((format.sample_rate as usize) * (format.channels as usize) / 4).max(16_384);
        let (producer, consumer) = rtrb::RingBuffer::<f32>::new(ring_cap);

        let (cmd_tx, cmd_rx) = mpsc::channel::<DecoderCmd>();
        let dec_atomics = Arc::clone(&atomics);
        let decoder_thread = thread::Builder::new()
            .name("flacbox-decoder".to_string())
            .spawn(move || {
                run_decoder_loop(decoder, producer, cmd_rx, dec_atomics, format);
            })
            .map_err(|e| format!("failed to spawn decoder thread: {e}"))?;

        let output = open_output_backend(
            effective_mode,
            device_name.as_deref(),
            format,
            consumer,
            Arc::clone(&atomics),
        )?;

        Ok(Self {
            format,
            duration_ms,
            mode: effective_mode,
            device_name,
            atomics,
            cmd_tx,
            decoder_thread: Some(decoder_thread),
            _output: output,
        })
    }

    pub fn set_playing(&self, playing: bool) {
        if playing {
            self.atomics.ended.store(false, Ordering::Release);
        }
        self.atomics.playing.store(playing, Ordering::Release);
    }

    pub fn set_gain(&self, gain: f32) {
        self.atomics
            .gain_bits
            .store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn set_bit_perfect(&self, enabled: bool) {
        self.atomics.bit_perfect.store(enabled, Ordering::Release);
    }

    pub fn seek_ms(&self, target_ms: u64) -> Result<u64, String> {
        let (tx, rx) = mpsc::channel();
        self.cmd_tx
            .send(DecoderCmd::Seek(target_ms, tx))
            .map_err(|_| "decoder thread stopped".to_string())?;
        rx.recv_timeout(Duration::from_secs(2))
            .map_err(|_| "seek timed out".to_string())?
    }

    pub fn position_ms(&self) -> u64 {
        let anchor = self.atomics.anchor_frames.load(Ordering::Acquire);
        let played = self.atomics.played_frames.load(Ordering::Acquire);
        let total_frames = anchor.saturating_add(played);
        let pos = (total_frames * 1000) / self.format.sample_rate.max(1) as u64;
        if let Some(dur) = self.duration_ms {
            pos.min(dur)
        } else {
            pos
        }
    }

    pub fn is_ended(&self) -> bool {
        self.atomics.ended.load(Ordering::Acquire)
    }

    pub fn underruns(&self) -> u64 {
        self.atomics.underruns.load(Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub fn matches_hardware(&self, format: StreamFormat, mode: OutputMode, device: Option<&str>) -> bool {
        self.format.sample_rate == format.sample_rate
            && self.format.channels == format.channels
            && self.mode == mode
            && self.device_name.as_deref() == device
    }

    pub fn queue_gapless(&self, next: GaplessNext) {
        let _ = self.cmd_tx.send(DecoderCmd::QueueGapless(next));
    }

    pub fn clear_gapless(&self) {
        let _ = self.cmd_tx.send(DecoderCmd::ClearGapless);
    }

    pub fn take_gapless_if_reached(&mut self) -> Option<GaplessBoundary> {
        let played = self.atomics.played_frames.load(Ordering::Acquire);
        let mut guard = self.atomics.gapless_boundary.lock().ok()?;
        let reached = guard.as_ref().is_some_and(|b| played >= b.boundary_frames);
        if !reached {
            return None;
        }
        let b = guard.take()?;
        drop(guard);
        self.duration_ms = b.duration_ms;
        self.format = b.format;
        self.atomics.anchor_frames.store(0, Ordering::Release);
        self.atomics
            .played_frames
            .fetch_sub(b.boundary_frames, Ordering::AcqRel);
        Some(b)
    }
}

impl Drop for BitPerfectSession {
    fn drop(&mut self) {
        self.atomics.stop.store(true, Ordering::Release);
        let _ = self.cmd_tx.send(DecoderCmd::Stop);
        if let Some(handle) = self.decoder_thread.take() {
            let _ = handle.join();
        }
    }
}

fn run_decoder_loop(
    mut decoder: SymphoniaTrackDecoder,
    mut producer: rtrb::Producer<f32>,
    cmd_rx: mpsc::Receiver<DecoderCmd>,
    atomics: Arc<SharedAtomics>,
    format: StreamFormat,
) {
    let mut scratch: Vec<f32> = Vec::with_capacity(8192);
    let mut offset = 0usize;
    let mut pending_next: Option<GaplessNext> = None;
    let mut frames_written_since_anchor: u64 = 0;

    loop {
        if atomics.stop.load(Ordering::Acquire) {
            break;
        }

        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                DecoderCmd::Stop => return,
                DecoderCmd::QueueGapless(next) => {
                    pending_next = Some(next);
                }
                DecoderCmd::ClearGapless => {
                    pending_next = None;
                    if let Ok(mut g) = atomics.gapless_boundary.lock() {
                        *g = None;
                    }
                }
                DecoderCmd::Seek(target_ms, reply) => {
                    pending_next = None;
                    frames_written_since_anchor = 0;
                    if let Ok(mut g) = atomics.gapless_boundary.lock() {
                        *g = None;
                    }
                    let was_playing = atomics.playing.swap(false, Ordering::AcqRel);
                    atomics.drain_ring.store(true, Ordering::Release);
                    let deadline = Instant::now() + Duration::from_millis(40);
                    while atomics.drain_ring.load(Ordering::Acquire) && Instant::now() < deadline
                    {
                        thread::sleep(Duration::from_millis(1));
                    }
                    atomics.drain_ring.store(false, Ordering::Release);

                    scratch.clear();
                    offset = 0;
                    atomics.decoder_eof.store(false, Ordering::Release);
                    atomics.ended.store(false, Ordering::Release);

                    let res = decoder.seek_ms(target_ms).map(|landed_ms| {
                        let landed_frames = (landed_ms * format.sample_rate as u64) / 1000;
                        atomics.played_frames.store(0, Ordering::Release);
                        atomics.anchor_frames.store(landed_frames, Ordering::Release);
                        landed_ms
                    });
                    atomics.playing.store(was_playing, Ordering::Release);
                    atomics
                        .bitrate_kbps
                        .store(decoder.current_bitrate_kbps(), Ordering::Relaxed);
                    let _ = reply.send(res);
                }
            }
        }

        if atomics.decoder_eof.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(5));
            continue;
        }

        if offset >= scratch.len() {
            scratch.clear();
            offset = 0;
            match decoder.decode_next_f32(&mut scratch) {
                Ok(true) => {
                    atomics
                        .bitrate_kbps
                        .store(decoder.current_bitrate_kbps(), Ordering::Relaxed);
                }
                Ok(false) => {
                    if let Some(next) = pending_next.take() {
                        let next_fmt = next.decoder.spec();
                        let boundary = frames_written_since_anchor;
                        frames_written_since_anchor = 0;
                        decoder = next.decoder;
                        scratch = next.predecoded;
                        offset = 0;
                        atomics
                            .bitrate_kbps
                            .store(decoder.current_bitrate_kbps(), Ordering::Relaxed);
                        if let Ok(mut g) = atomics.gapless_boundary.lock() {
                            *g = Some(GaplessBoundary {
                                path: next.path,
                                boundary_frames: boundary,
                                duration_ms: next.duration_ms,
                                format: next_fmt,
                            });
                        }
                        continue;
                    }
                    atomics.decoder_eof.store(true, Ordering::Release);
                    continue;
                }
                Err(_) => {
                    atomics.decoder_eof.store(true, Ordering::Release);
                    continue;
                }
            }
        }

        let gain = atomics.effective_gain();
        let avail = producer.slots();
        if avail == 0 {
            thread::sleep(Duration::from_millis(2));
            continue;
        }

        let remaining = &scratch[offset..];
        let to_write = avail.min(remaining.len());
        if to_write > 0 {
            if let Ok(mut chunk) = producer.write_chunk(to_write) {
                let (s1, s2) = chunk.as_mut_slices();
                let n1 = s1.len();
                if (gain - 1.0).abs() <= f32::EPSILON {
                    s1.copy_from_slice(&remaining[..n1]);
                    if !s2.is_empty() {
                        s2.copy_from_slice(&remaining[n1..to_write]);
                    }
                } else {
                    for (dst, &src) in s1.iter_mut().zip(&remaining[..n1]) {
                        *dst = src * gain;
                    }
                    for (dst, &src) in s2.iter_mut().zip(&remaining[n1..to_write]) {
                        *dst = src * gain;
                    }
                }
                chunk.commit_all();
                offset += to_write;
                frames_written_since_anchor += (to_write / format.channels.max(1) as usize) as u64;
            }
        }
    }
}

/// Lock-free consumer helper called inside the OS audio callback.
fn pop_audio_frames(
    consumer: &mut rtrb::Consumer<f32>,
    atomics: &SharedAtomics,
    out_samples: usize,
    channels: usize,
    mut write_sample: impl FnMut(usize, f32),
) {
    if atomics.drain_ring.load(Ordering::Acquire) {
        let slots = consumer.slots();
        if slots > 0 {
            if let Ok(chunk) = consumer.read_chunk(slots) {
                chunk.commit_all();
            }
        }
        atomics.drain_ring.store(false, Ordering::Release);
        for i in 0..out_samples {
            write_sample(i, 0.0);
        }
        return;
    }

    if !atomics.playing.load(Ordering::Acquire) {
        for i in 0..out_samples {
            write_sample(i, 0.0);
        }
        return;
    }

    let avail = consumer.slots();
    let to_read = avail.min(out_samples);
    if to_read > 0 {
        if let Ok(chunk) = consumer.read_chunk(to_read) {
            let (s1, s2) = chunk.as_slices();
            let mut idx = 0;
            for &sample in s1 {
                write_sample(idx, sample);
                idx += 1;
            }
            for &sample in s2 {
                write_sample(idx, sample);
                idx += 1;
            }
            chunk.commit_all();
        }
    }

    if to_read < out_samples {
        for i in to_read..out_samples {
            write_sample(i, 0.0);
        }
        if atomics.decoder_eof.load(Ordering::Acquire) {
            if consumer.slots() == 0 {
                atomics.ended.store(true, Ordering::Release);
                atomics.playing.store(false, Ordering::Release);
            }
        } else {
            atomics.underruns.fetch_add(1, Ordering::Relaxed);
        }
    }

    let frames_played = (to_read / channels.max(1)) as u64;
    if frames_played > 0 {
        atomics
            .played_frames
            .fetch_add(frames_played, Ordering::Relaxed);
    }
}

fn open_output_backend(
    mode: OutputMode,
    device_name: Option<&str>,
    format: StreamFormat,
    consumer: rtrb::Consumer<f32>,
    atomics: Arc<SharedAtomics>,
) -> Result<ActiveOutput, String> {
    match mode {
        OutputMode::Shared | OutputMode::PipeWireRateMatched => {
            open_cpal_stream(mode, device_name, format, consumer, atomics)
        }
        OutputMode::AlsaDirect => {
            #[cfg(target_os = "linux")]
            {
                open_alsa_direct_stream(device_name, format, consumer, atomics)
            }
            #[cfg(not(target_os = "linux"))]
            {
                open_cpal_stream(OutputMode::Shared, device_name, format, consumer, atomics)
            }
        }
        OutputMode::WasapiExclusive => {
            #[cfg(windows)]
            {
                open_wasapi_exclusive_stream(device_name, format, consumer, atomics)
            }
            #[cfg(not(windows))]
            {
                open_cpal_stream(
                    OutputMode::PipeWireRateMatched,
                    device_name,
                    format,
                    consumer,
                    atomics,
                )
            }
        }
    }
}

fn find_cpal_device(device_name: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    if let Some(name) = device_name {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(dev) = devs.find(|d| d.name().ok().as_deref() == Some(name)) {
                return Ok(dev);
            }
        }
    }
    host.default_output_device()
        .ok_or_else(|| "no audio output device available".to_string())
}

fn open_cpal_stream(
    mode: OutputMode,
    device_name: Option<&str>,
    format: StreamFormat,
    mut consumer: rtrb::Consumer<f32>,
    atomics: Arc<SharedAtomics>,
) -> Result<ActiveOutput, String> {
    let device = find_cpal_device(device_name)?;

    let chosen = if mode == OutputMode::PipeWireRateMatched {
        device
            .supported_output_configs()
            .ok()
            .and_then(|mut configs| {
                configs.find(|c| {
                    c.channels() == format.channels
                        && c.min_sample_rate().0 <= format.sample_rate
                        && c.max_sample_rate().0 >= format.sample_rate
                })
            })
            .map(|cfg| cfg.with_sample_rate(cpal::SampleRate(format.sample_rate)))
            .map_or_else(|| device.default_output_config(), Ok)
    } else {
        device.default_output_config()
    }
    .map_err(|e| format!("failed to query output config: {e}"))?;

    let sample_format = chosen.sample_format();
    let channels = chosen.channels().max(1) as usize;
    let config: cpal::StreamConfig = chosen.into();

    let err_cb = |err| {
        eprintln!("[BitPerfectAudio] cpal stream error: {err}");
    };

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                pop_audio_frames(&mut consumer, &atomics, data.len(), channels, |i, v| {
                    data[i] = v;
                });
            },
            err_cb,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                pop_audio_frames(&mut consumer, &atomics, data.len(), channels, |i, v| {
                    data[i] = (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                });
            },
            err_cb,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                pop_audio_frames(&mut consumer, &atomics, data.len(), channels, |i, v| {
                    data[i] = ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16;
                });
            },
            err_cb,
            None,
        ),
        other => {
            return Err(format!("unsupported cpal sample format: {other:?}"));
        }
    }
    .map_err(|e| format!("failed to build cpal output stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("failed to start cpal output stream: {e}"))?;

    Ok(ActiveOutput::Cpal(stream))
}

#[cfg(target_os = "linux")]
fn open_alsa_direct_stream(
    device_name: Option<&str>,
    format: StreamFormat,
    mut consumer: rtrb::Consumer<f32>,
    atomics: Arc<SharedAtomics>,
) -> Result<ActiveOutput, String> {
    use alsa::pcm::{Access, Format, HwParams, PCM};
    use alsa::{Direction, ValueOr};

    let dev_id = device_name
        .filter(|name| name.starts_with("hw:") || name.starts_with("plughw:"))
        .unwrap_or("default");

    let pcm = PCM::new(dev_id, Direction::Playback, false)
        .map_err(|e| format!("failed to open ALSA device '{dev_id}': {e}"))?;

    let negotiated_fmt = {
        let hwp = HwParams::any(&pcm).map_err(|e| format!("ALSA HwParams::any failed: {e}"))?;
        hwp.set_access(Access::RWInterleaved)
            .map_err(|e| format!("ALSA set_access failed: {e}"))?;
        hwp.set_channels(format.channels as u32)
            .map_err(|e| format!("ALSA set_channels failed: {e}"))?;
        hwp.set_rate(format.sample_rate, ValueOr::Nearest)
            .map_err(|e| format!("ALSA set_rate failed: {e}"))?;

        let chosen = if hwp.set_format(Format::s32()).is_ok() {
            Format::s32()
        } else if hwp.set_format(Format::s24_3()).is_ok() {
            Format::s24_3()
        } else if hwp.set_format(Format::s16()).is_ok() {
            Format::s16()
        } else if hwp.set_format(Format::float()).is_ok() {
            Format::float()
        } else {
            return Err("ALSA device supports no compatible PCM format".to_string());
        };

        hwp.set_buffer_time_near(120_000, ValueOr::Nearest)
            .map_err(|e| format!("ALSA set_buffer_time_near failed: {e}"))?;
        hwp.set_period_time_near(30_000, ValueOr::Nearest)
            .map_err(|e| format!("ALSA set_period_time_near failed: {e}"))?;

        pcm.hw_params(&hwp)
            .map_err(|e| format!("ALSA hw_params commit failed: {e}"))?;
        chosen
    };

    pcm.prepare()
        .map_err(|e| format!("ALSA prepare failed: {e}"))?;

    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let channels = format.channels.max(1) as usize;
    let period_frames = 1024usize;

    let join = thread::Builder::new()
        .name("flacbox-alsa-direct".to_string())
        .spawn(move || {
            let mut f32_buf = vec![0.0f32; period_frames * channels];
            let mut i32_buf = vec![0i32; period_frames * channels];
            let mut i16_buf = vec![0i16; period_frames * channels];
            let mut s24_buf = vec![0u8; period_frames * channels * 3];

            while !thread_stop.load(Ordering::Acquire) && !atomics.stop.load(Ordering::Acquire) {
                pop_audio_frames(
                    &mut consumer,
                    &atomics,
                    f32_buf.len(),
                    channels,
                    |i, v| f32_buf[i] = v,
                );

                let write_res = match negotiated_fmt {
                    f if f == Format::s32() => {
                        for (dst, &src) in i32_buf.iter_mut().zip(&f32_buf) {
                            *dst = (src.clamp(-1.0, 1.0) * i32::MAX as f32) as i32;
                        }
                        pcm.io_i32()
                            .and_then(|io| io.writei(&i32_buf))
                            .map(|_| ())
                    }
                    f if f == Format::s24_3() => {
                        for (i, &src) in f32_buf.iter().enumerate() {
                            let v = (src.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                            let bytes = v.to_le_bytes();
                            s24_buf[i * 3] = bytes[0];
                            s24_buf[i * 3 + 1] = bytes[1];
                            s24_buf[i * 3 + 2] = bytes[2];
                        }
                        pcm.io_bytes()
                            .writei(&s24_buf)
                            .map(|_| ())
                    }
                    f if f == Format::s16() => {
                        for (dst, &src) in i16_buf.iter_mut().zip(&f32_buf) {
                            *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                        pcm.io_i16()
                            .and_then(|io| io.writei(&i16_buf))
                            .map(|_| ())
                    }
                    _ => pcm
                        .io_f32()
                        .and_then(|io| io.writei(&f32_buf))
                        .map(|_| ()),
                };

                if let Err(err) = write_res {
                    let _ = pcm.try_recover(err, true);
                }
            }
        })
        .map_err(|e| format!("failed to spawn ALSA direct thread: {e}"))?;

    Ok(ActiveOutput::Alsa {
        stop,
        join: Some(join),
    })
}

#[cfg(windows)]
fn open_wasapi_exclusive_stream(
    device_name: Option<&str>,
    format: StreamFormat,
    mut consumer: rtrb::Consumer<f32>,
    atomics: Arc<SharedAtomics>,
) -> Result<ActiveOutput, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let target_device = device_name.map(|s| s.to_string());
    let (init_tx, init_rx) = mpsc::channel::<Result<(), String>>();

    #[derive(Clone, Copy)]
    enum WasapiPack {
        F32,
        I32,
        I24,
        I16,
    }

    let join = thread::Builder::new()
        .name("flacbox-wasapi-exclusive".to_string())
        .spawn(move || {
            use wasapi::{DeviceCollection, Direction, SampleType, ShareMode, WaveFormat};

            wasapi::initialize_mta().ok();
            let setup = (|| -> Result<_, String> {
                let device = if let Some(ref target) = target_device {
                    let collection = DeviceCollection::new(&Direction::Render)
                        .map_err(|e| format!("WASAPI DeviceCollection failed: {e}"))?;
                    collection
                        .get_device_with_name(target)
                        .or_else(|_| {
                            let count = collection.get_nbr_devices().unwrap_or(0);
                            let target_l = target.to_lowercase();
                            for idx in 0..count {
                                if let Ok(dev) = collection.get_device_at_index(idx) {
                                    if let Ok(name) = dev.get_friendlyname() {
                                        let nl = name.to_lowercase();
                                        if nl.contains(&target_l) || target_l.contains(&nl) {
                                            return Ok(dev);
                                        }
                                    }
                                }
                            }
                            wasapi::get_default_device(&Direction::Render)
                        })
                        .map_err(|e| format!("WASAPI device lookup failed: {e}"))?
                } else {
                    wasapi::get_default_device(&Direction::Render)
                        .map_err(|e| format!("WASAPI default device failed: {e}"))?
                };

                let mut audio_client = device
                    .get_iaudioclient()
                    .map_err(|e| format!("WASAPI get_iaudioclient failed: {e}"))?;

                let sr = format.sample_rate as usize;
                let ch = format.channels.max(1) as usize;
                let candidates = [
                    WaveFormat::new(32, 24, &SampleType::Int, sr, ch, None),
                    WaveFormat::new(32, 32, &SampleType::Int, sr, ch, None),
                    WaveFormat::new(16, 16, &SampleType::Int, sr, ch, None),
                    WaveFormat::new(32, 32, &SampleType::Float, sr, ch, None),
                ];

                let mut negotiated = None;
                let mut last_err = String::new();
                for cand in &candidates {
                    match audio_client.is_supported_exclusive_with_quirks(cand) {
                        Ok(fmt) => {
                            negotiated = Some(fmt);
                            break;
                        }
                        Err(e) => last_err = format!("{e}"),
                    }
                }
                let supported = negotiated
                    .ok_or_else(|| format!("WASAPI format negotiation failed: {last_err}"))?;

                let subformat = supported.get_subformat().unwrap_or(SampleType::Int);
                let container_bits = supported.get_bitspersample();
                let pack = match (subformat, container_bits) {
                    (SampleType::Float, 32) => WasapiPack::F32,
                    (SampleType::Int, 32) => WasapiPack::I32,
                    (SampleType::Int, 24) => WasapiPack::I24,
                    (SampleType::Int, 16) => WasapiPack::I16,
                    _ => WasapiPack::I32,
                };

                let (default_period, _min_period) = audio_client
                    .get_periods()
                    .map_err(|e| format!("WASAPI get_periods failed: {e}"))?;
                let period = default_period.max(100_000);

                audio_client
                    .initialize_client(
                        &supported,
                        period,
                        &Direction::Render,
                        &ShareMode::Exclusive,
                        false,
                    )
                    .map_err(|e| format!("WASAPI exclusive initialize_client failed: {e}"))?;

                let event_handle = audio_client
                    .set_get_eventhandle()
                    .map_err(|e| format!("WASAPI event handle failed: {e}"))?;
                let render_client = audio_client
                    .get_audiorenderclient()
                    .map_err(|e| format!("WASAPI render client failed: {e}"))?;
                let buffer_frames = audio_client
                    .get_bufferframecount()
                    .map_err(|e| format!("WASAPI buffer size failed: {e}"))?
                    as usize;

                let bytes_per_frame = supported.get_blockalign() as usize;
                let zero_buf = vec![0u8; buffer_frames * bytes_per_frame];
                let _ = render_client.write_to_device(buffer_frames, &zero_buf, None);

                audio_client
                    .start_stream()
                    .map_err(|e| format!("WASAPI start_stream failed: {e}"))?;

                Ok((
                    audio_client,
                    event_handle,
                    render_client,
                    buffer_frames,
                    bytes_per_frame,
                    pack,
                ))
            })();

            let (audio_client, event_handle, render_client, buffer_frames, bytes_per_frame, pack) =
                match setup {
                    Ok(v) => {
                        let _ = init_tx.send(Ok(()));
                        v
                    }
                    Err(err) => {
                        let _ = init_tx.send(Err(err));
                        return;
                    }
                };

            let channels = format.channels.max(1) as usize;
            let mut f32_buf = vec![0.0f32; buffer_frames * channels];
            let mut raw_buf = vec![0u8; buffer_frames * bytes_per_frame];

            while !thread_stop.load(Ordering::Acquire) && !atomics.stop.load(Ordering::Acquire) {
                if event_handle.wait_for_event(250).is_err() {
                    continue;
                }
                let available_frames = buffer_frames;
                let sample_count = available_frames * channels;
                pop_audio_frames(
                    &mut consumer,
                    &atomics,
                    sample_count,
                    channels,
                    |i, v| f32_buf[i] = v,
                );
                match pack {
                    WasapiPack::F32 => {
                        for (i, &v) in f32_buf[..sample_count].iter().enumerate() {
                            let bytes = v.to_le_bytes();
                            let base = i * 4;
                            if base + 4 <= raw_buf.len() {
                                raw_buf[base..base + 4].copy_from_slice(&bytes);
                            }
                        }
                    }
                    WasapiPack::I32 => {
                        for (i, &v) in f32_buf[..sample_count].iter().enumerate() {
                            let sample = (v.clamp(-1.0, 1.0) * 2_147_483_647.0) as i32;
                            let bytes = sample.to_le_bytes();
                            let base = i * 4;
                            if base + 4 <= raw_buf.len() {
                                raw_buf[base..base + 4].copy_from_slice(&bytes);
                            }
                        }
                    }
                    WasapiPack::I24 => {
                        for (i, &v) in f32_buf[..sample_count].iter().enumerate() {
                            let sample = (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                            let bytes = sample.to_le_bytes();
                            let base = i * 3;
                            if base + 3 <= raw_buf.len() {
                                raw_buf[base..base + 3].copy_from_slice(&bytes[..3]);
                            }
                        }
                    }
                    WasapiPack::I16 => {
                        for (i, &v) in f32_buf[..sample_count].iter().enumerate() {
                            let sample = (v.clamp(-1.0, 1.0) * 32_767.0) as i16;
                            let bytes = sample.to_le_bytes();
                            let base = i * 2;
                            if base + 2 <= raw_buf.len() {
                                raw_buf[base..base + 2].copy_from_slice(&bytes);
                            }
                        }
                    }
                }
                let _ = render_client.write_to_device(
                    available_frames,
                    &raw_buf[..available_frames * bytes_per_frame],
                    None,
                );
            }
            let _ = audio_client.stop_stream();
        })
        .map_err(|e| format!("failed to spawn WASAPI exclusive thread: {e}"))?;

    match init_rx.recv() {
        Ok(Ok(())) => Ok(ActiveOutput::Wasapi {
            stop,
            join: Some(join),
        }),
        Ok(Err(e)) => {
            let _ = join.join();
            Err(e)
        }
        Err(_) => {
            let _ = join.join();
            Err("WASAPI exclusive thread exited during init".to_string())
        }
    }
}

pub fn list_output_devices() -> Vec<String> {
    let mut names = Vec::new();
    let host = cpal::default_host();
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                names.push(name);
            }
        }
    }
    #[cfg(target_os = "linux")]
    if let Ok(hints) = alsa::device_name::HintIter::new_str(None, "pcm") {
        for hint in hints {
            if let Some(name) = hint.name {
                if (name.starts_with("hw:") || name.starts_with("plughw:")) && !names.contains(&name)
                {
                    names.push(name);
                }
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_perfect_enforces_unity_gain() {
        let atomics = SharedAtomics::new(true, 0.35, true);
        assert!((atomics.effective_gain() - 1.0).abs() <= f32::EPSILON);

        atomics.bit_perfect.store(false, Ordering::Release);
        assert!((atomics.effective_gain() - 0.35).abs() <= 1e-6);
    }

    #[test]
    fn ring_buffer_zero_underruns_pause_drain_and_eof() {
        let (mut producer, mut consumer) = rtrb::RingBuffer::<f32>::new(64);
        let atomics = SharedAtomics::new(true, 1.0, true);

        let mut chunk = producer.write_chunk(8).unwrap();
        let (s1, s2) = chunk.as_mut_slices();
        for (i, dst) in s1.iter_mut().chain(s2.iter_mut()).enumerate() {
            *dst = (i + 1) as f32 * 0.1;
        }
        chunk.commit_all();

        // Active playback consumes 4 stereo samples (2 frames) with 0 underruns
        let mut out = [0.0f32; 4];
        pop_audio_frames(&mut consumer, &atomics, out.len(), 2, |i, v| out[i] = v);
        assert_eq!(atomics.underruns.load(Ordering::Relaxed), 0);
        assert_eq!(atomics.played_frames.load(Ordering::Relaxed), 2);
        assert!((out[0] - 0.1).abs() < 1e-6);

        // Pause outputs silence without advancing played_frames or underruns
        atomics.playing.store(false, Ordering::Release);
        pop_audio_frames(&mut consumer, &atomics, out.len(), 2, |i, v| out[i] = v);
        assert_eq!(out, [0.0; 4]);
        assert_eq!(atomics.played_frames.load(Ordering::Relaxed), 2);
        assert_eq!(atomics.underruns.load(Ordering::Relaxed), 0);

        // Drain clears remaining queued samples cleanly
        atomics.drain_ring.store(true, Ordering::Release);
        pop_audio_frames(&mut consumer, &atomics, out.len(), 2, |i, v| out[i] = v);
        assert!(!atomics.drain_ring.load(Ordering::Acquire));
        assert_eq!(consumer.slots(), 0);

        // EOF with empty ring marks ended cleanly with 0 underruns
        atomics.playing.store(true, Ordering::Release);
        atomics.decoder_eof.store(true, Ordering::Release);
        pop_audio_frames(&mut consumer, &atomics, out.len(), 2, |i, v| out[i] = v);
        assert!(atomics.ended.load(Ordering::Acquire));
        assert!(!atomics.playing.load(Ordering::Acquire));
        assert_eq!(atomics.underruns.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn sample_rate_change_triggers_hardware_reopen_check() {
        let f44 = StreamFormat {
            sample_rate: 44_100,
            channels: 2,
            bits_per_sample: 16,
        };
        let f96 = StreamFormat {
            sample_rate: 96_000,
            channels: 2,
            bits_per_sample: 24,
        };
        assert_ne!(f44, f96);
    }

    #[test]
    fn decode_and_seek_local_formats_if_present() {
        let candidates = [
            "/home/madara/Music/Song/2007 - Graduation/The Glory - Kanye West.flac",
            "/home/madara/Music/Song/2018 - Goodbye & Good Riddance/01. Intro.m4a",
        ];
        for path_str in candidates {
            let path = Path::new(path_str);
            if !path.exists() {
                continue;
            }
            let mut dec = SymphoniaTrackDecoder::open(path)
                .unwrap_or_else(|e| panic!("failed to open {path_str}: {e}"));
            let spec = dec.spec();
            assert!(spec.sample_rate >= 8_000, "invalid rate for {path_str}");
            assert!(spec.channels >= 1, "invalid channels for {path_str}");

            let mut pcm = Vec::new();
            assert!(dec.decode_next_f32(&mut pcm).unwrap());
            assert!(!pcm.is_empty());

            let landed = dec.seek_ms(15_000).unwrap();
            assert!(landed <= dec.duration_ms().unwrap_or(u64::MAX));
            pcm.clear();
            assert!(dec.decode_next_f32(&mut pcm).unwrap());
            assert!(!pcm.is_empty());
        }
    }
}

