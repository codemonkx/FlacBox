use std::fs::File;
use std::path::Path;
use std::time::Duration;

use symphonia::core::{
    audio::{SampleBuffer, SignalSpec},
    codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL},
    errors::Error,
    formats::{FormatOptions, FormatReader},
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
    units::Time,
};
use symphonia::default::{get_probe, get_codecs};

use rodio::{source::SeekError, Source};

pub struct SymphoniaSource {
    decoder: Box<dyn Decoder>,
    current_frame_offset: usize,
    format: Box<dyn FormatReader>,
    total_duration: Option<Time>,
    buffer: SampleBuffer<f32>,
    spec: SignalSpec,
    spec_initialized: bool,
}

impl SymphoniaSource {
    pub fn new(path: &Path) -> Result<Self, std::io::Error> {
        Self::from_file(File::open(path)?, None)
    }

    pub fn new_with_extension(path: &Path, extension: &str) -> Result<Self, std::io::Error> {
        Self::from_file(File::open(path)?, Some(extension))
    }

    fn from_file(file: File, extension: Option<&str>) -> Result<Self, std::io::Error> {
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        Self::from_mss(mss, extension)
    }

    fn from_mss(mss: MediaSourceStream, extension: Option<&str>) -> Result<Self, std::io::Error> {
        let mut hint = Hint::new();
        if let Some(ext) = extension {
            hint.with_extension(ext);
        }
        let format_opts: FormatOptions = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let metadata_opts: MetadataOptions = Default::default();
        let probed = get_probe().format(&hint, mss, &format_opts, &metadata_opts)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        // Select the first supported track
        let track_id = probed
            .format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "No track with supported codec"))?
            .id;

        let track = probed
            .format
            .tracks()
            .iter()
            .find(|track| track.id == track_id)
            .unwrap();

        let decoder = get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        let total_duration = track
            .codec_params
            .time_base
            .zip(track.codec_params.n_frames)
            .map(|(base, frames)| base.calc_time(frames));

        // Initialize with placeholder spec - will be updated after first decode
        // The track metadata can be wrong (e.g., ALAC in MP4 reports sample_rate=1)
        let signal_spec = SignalSpec {
            channels: track.codec_params.channels.unwrap_or(symphonia::core::audio::Channels::FRONT_LEFT | symphonia::core::audio::Channels::FRONT_RIGHT),
            rate: 44100, // placeholder, will be corrected on first decode
        };

        let buffer = SampleBuffer::<f32>::new(0, signal_spec);

        Ok(Self {
            decoder,
            current_frame_offset: 0,
            format: probed.format,
            total_duration,
            buffer,
            spec: signal_spec,
            spec_initialized: false,
        })
    }

    fn ensure_spec_initialized(&mut self) -> Result<(), std::io::Error> {
        if self.spec_initialized {
            return Ok(());
        }

        // Decode first packet to get actual spec
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(Error::ResetRequired) => continue,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, "No audio packets found"));
                }
                Err(e) => return Err(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())),
            };

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let specs = *decoded.spec();
                    self.spec = specs;
                    self.spec_initialized = true;
                    self.buffer = SampleBuffer::<f32>::new(decoded.frames() as u64, specs);
                    self.buffer.copy_interleaved_ref(decoded);
                    self.current_frame_offset = 0;
                    return Ok(());
                }
                Err(_) => continue,
            }
        }
    }
}

impl Source for SymphoniaSource {
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.buffer.samples().len())
    }

    fn channels(&self) -> u16 {
        self.spec.channels.count() as u16
    }

    fn sample_rate(&self) -> u32 {
        self.spec.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        self.total_duration.map(|Time { seconds, frac }| {
            // `frac` is the fractional part of a second (0.0..1.0), so convert
            // it to nanoseconds. The old `(1.0 / frac)` produced nonsense such
            // as a 20 s file reporting nearly a minute.
            let nanos = (frac * 1_000_000_000.0).clamp(0.0, 999_999_999.0) as u32;
            Duration::new(seconds, nanos)
        })
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        use symphonia::core::formats::{SeekMode, SeekTo};

        // Rodio may seek before the first sample is requested; make sure the
        // real channel count and sample rate are known first.
        if !self.spec_initialized {
            self.ensure_spec_initialized()
                .map_err(|e| SeekError::Other(Box::new(e)))?;
        }

        let seek_beyond_end = self
            .total_duration()
            .is_some_and(|dur| dur.saturating_sub(pos).as_millis() < 1);
        let time = if seek_beyond_end {
            let dur = self.total_duration().expect("guarded by is_some_and");
            // Some demuxers can only seek to just before the end of the stream.
            dur.saturating_sub(Duration::from_millis(1)).as_secs_f64().into()
        } else {
            pos.as_secs_f64().into()
        };

        // Keep the next sample on a channel boundary.
        let channel_offset = self.current_frame_offset % self.spec.channels.count();

        let seeked = self
            .format
            .seek(SeekMode::Accurate, SeekTo::Time { time, track_id: None })
            .map_err(|e| SeekError::Other(Box::new(e)))?;

        // Drop any decoder state tied to the old position (e.g. MP3/AAC frame
        // memory); this is what symphonia recommends after a seek.
        self.decoder.reset();

        // Demuxers seek to the closest packet *before* the requested timestamp;
        // walk forward to the packet containing the target frame, then start
        // reading at the matching sample offset.
        let mut frames_to_skip = seeked.required_ts.saturating_sub(seeked.actual_ts);
        let mut decode_retries = 0usize;

        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(Error::ResetRequired) => continue,
                Err(e) => return Err(SeekError::Other(Box::new(e))),
            };
            if packet.track_id() != seeked.track_id {
                continue;
            }

            let packet_frames = packet.dur();
            if packet_frames > 0 && packet_frames <= frames_to_skip {
                frames_to_skip -= packet_frames;
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let channels = spec.channels.count();
                    self.spec = spec;
                    self.spec_initialized = true;
                    self.buffer = SampleBuffer::<f32>::new(decoded.frames() as u64, spec);
                    self.buffer.copy_interleaved_ref(decoded);

                    let offset =
                        (frames_to_skip as usize).saturating_mul(channels) + channel_offset;
                    self.current_frame_offset = offset.min(self.buffer.samples().len());
                    return Ok(());
                }
                Err(_) if decode_retries < 3 => {
                    // Drop the unreadable frame; resume from the next one.
                    decode_retries += 1;
                    frames_to_skip = 0;
                }
                Err(e) => return Err(SeekError::Other(Box::new(e))),
            }
        }
    }
}

impl Iterator for SymphoniaSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.spec_initialized {
            if let Err(_) = self.ensure_spec_initialized() {
                return None;
            }
        }

        if self.current_frame_offset < self.buffer.samples().len() {
            let sample = self.buffer.samples()[self.current_frame_offset];
            self.current_frame_offset += 1;
            return Some(sample);
        }

        // Need to decode more
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(Error::ResetRequired) => continue,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return None,
                Err(_) => return None,
            };

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let specs = *decoded.spec();
                    // Update spec if it changed (shouldn't happen but just in case)
                    if !self.spec_initialized || specs.rate != self.spec.rate || specs.channels != self.spec.channels {
                        self.spec = specs;
                        self.spec_initialized = true;
                    }
                    self.buffer = SampleBuffer::<f32>::new(decoded.frames() as u64, specs);
                    self.buffer.copy_interleaved_ref(decoded);
                    self.current_frame_offset = 0;
                    
                    if self.buffer.samples().is_empty() {
                        continue;
                    }
                    
                    let sample = self.buffer.samples()[0];
                    self.current_frame_offset = 1;
                    return Some(sample);
                }
                Err(_) => continue,
            }
        }
    }
}