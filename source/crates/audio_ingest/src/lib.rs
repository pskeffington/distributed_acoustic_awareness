#![forbid(unsafe_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::time::{Duration, Instant};
use thiserror::Error;

mod process;
pub use process::{FfmpegProcessSource, FfmpegSourceConfig};

// Limits apply per session and separately to each ring, excluding consumers and FFmpeg.
pub const MAX_PCM_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_FRAME_BYTES: usize = 192_000 * 8 * 4;
pub const MAX_QUEUE_DEPTH: usize = 4096;
const BYTES_PER_F32_SAMPLE: usize = 4;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 8;
const MAX_FRAME_DURATION_MS: u32 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IngestError {
    #[error("invalid ingest configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("non-finite sample detected in frame {frame_seq} at sample index {sample_index}")]
    NonFiniteSample { frame_seq: u64, sample_index: usize },
    #[error("invalid input length {actual} (maximum {limit})")]
    InvalidLength { actual: usize, limit: usize },
    #[error("PCM memory ceiling exceeded")]
    MemoryLimit,
    #[error("FFmpeg cleanup did not complete")]
    Cleanup,
    #[error("stream read timed out")]
    Timeout,
    #[error("stream reached end of file")]
    Eof,
    #[error("stream I/O error: {0}")]
    Io(String),
    #[error("reconnect budget exhausted after {attempts} attempts")]
    ReconnectExhausted { attempts: u32 },
    #[error("downstream receiver disconnected")]
    ReceiverDisconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestConfig {
    pub sensor_id: String,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub frame_duration_ms: u32,
    pub queue_capacity: usize,
    /// Per-session PCM ceiling, including decoder output in flight and queued samples.
    #[serde(default = "default_pcm_limit")]
    pub max_pcm_bytes: usize,
    pub read_timeout: Duration,
    pub reconnect_backoff_initial: Duration,
    pub reconnect_backoff_max: Duration,
    pub max_reconnect_attempts: u32,
}

fn default_pcm_limit() -> usize {
    MAX_PCM_BYTES
}

impl IngestConfig {
    pub fn validate(&self) -> Result<(), IngestError> {
        if !(1..=64).contains(&self.sensor_id.len())
            || !self
                .sensor_id
                .bytes()
                .enumerate()
                .all(|(i, b)| b.is_ascii_alphanumeric() || (i > 0 && matches!(b, b'-' | b'_')))
        {
            return Err(IngestError::InvalidConfig("invalid v1 sensor_id"));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(IngestError::InvalidConfig(
                "sample_rate_hz must lie within [8000, 192000]",
            ));
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(IngestError::InvalidConfig(
                "channels must lie within [1, 8]",
            ));
        }
        if !(1..=MAX_FRAME_DURATION_MS).contains(&self.frame_duration_ms) {
            return Err(IngestError::InvalidConfig(
                "frame_duration_ms must lie within [1, 1000]",
            ));
        }
        let samples_per_channel_num = u64::from(self.sample_rate_hz)
            .checked_mul(u64::from(self.frame_duration_ms))
            .ok_or(IngestError::InvalidConfig("frame size arithmetic overflow"))?;
        if (samples_per_channel_num / 1_000) * 1_000 != samples_per_channel_num {
            return Err(IngestError::InvalidConfig(
                "sample_rate_hz * frame_duration_ms must yield an exact integer sample count",
            ));
        }
        if self.queue_capacity == 0 {
            return Err(IngestError::InvalidConfig(
                "queue_capacity must be at least 1",
            ));
        }
        if self.read_timeout.is_zero() {
            return Err(IngestError::InvalidConfig(
                "read_timeout must be greater than zero",
            ));
        }
        if self.reconnect_backoff_max < self.reconnect_backoff_initial {
            return Err(IngestError::InvalidConfig(
                "reconnect_backoff_max must be >= reconnect_backoff_initial",
            ));
        }
        // One read, two pending, one decoded, and the entire bounded queue.
        let bytes = self.bytes_per_frame()?;
        if self.max_pcm_bytes > MAX_PCM_BYTES
            || self.queue_capacity > MAX_QUEUE_DEPTH
            || bytes > MAX_FRAME_BYTES
            || bytes
                .checked_mul(self.queue_capacity + 4)
                .is_none_or(|n| n > self.max_pcm_bytes)
        {
            return Err(IngestError::MemoryLimit);
        }

        Ok(())
    }

    /// Total interleaved Float32 samples per frame across all channels.
    pub fn samples_per_frame(&self) -> Result<usize, IngestError> {
        let frames_per_channel = u64::from(self.sample_rate_hz)
            .checked_mul(u64::from(self.frame_duration_ms))
            .ok_or(IngestError::InvalidConfig("sample count overflow"))?
            / 1_000;
        let total = frames_per_channel
            .checked_mul(u64::from(self.channels))
            .ok_or(IngestError::InvalidConfig("channel sample count overflow"))?;
        usize::try_from(total)
            .map_err(|_| IngestError::InvalidConfig("samples_per_frame exceeds usize"))
    }

    /// Exact byte length of one complete Float32 little-endian PCM frame.
    pub fn bytes_per_frame(&self) -> Result<usize, IngestError> {
        self.samples_per_frame()?
            .checked_mul(BYTES_PER_F32_SAMPLE)
            .ok_or(IngestError::InvalidConfig("bytes_per_frame overflow"))
    }
}

/// Volatile in-memory Float32 PCM frame. Never persisted to disk.
#[derive(Clone, PartialEq)]
pub struct VolatilePcmFrame {
    pub sensor_id: String,
    pub sequence_number: u64,
    /// Monotonic host receipt time relative to the ingest session epoch.
    /// Not a synchronized capture timestamp.
    pub host_receipt_monotonic_ns: u64,
    /// Host wall-clock receipt time for operational telemetry only.
    pub host_receipt_utc: DateTime<Utc>,
    /// Qualified synchronized capture timestamp, if supplied by a clock provider.
    /// Always `None` for raw host-receipt ingest.
    pub capture_timestamp_utc: Option<DateTime<Utc>>,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub samples: Box<[f32]>,
}

impl std::fmt::Debug for VolatilePcmFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VolatilePcmFrame")
            .field("sequence_number", &self.sequence_number)
            .field("sample_count", &self.samples.len())
            .finish_non_exhaustive()
    }
}

/// Bounded in-memory ring buffer for volatile PCM frames.
#[derive(Debug)]
pub struct VolatileRingBuffer {
    capacity: usize,
    frames: VecDeque<VolatilePcmFrame>,
    evicted_total: u64,
}

impl VolatileRingBuffer {
    pub fn new(capacity: usize) -> Result<Self, IngestError> {
        if capacity > MAX_QUEUE_DEPTH {
            return Err(IngestError::MemoryLimit);
        }
        if capacity == 0 {
            return Err(IngestError::InvalidConfig(
                "ring buffer capacity must be at least 1",
            ));
        }
        Ok(Self {
            capacity,
            frames: VecDeque::with_capacity(capacity),
            evicted_total: 0,
        })
    }

    pub fn push(&mut self, frame: VolatilePcmFrame) -> Result<(), IngestError> {
        // Equal per-slot shares guarantee the ring budget even for mixed frame sizes.
        if frame.sensor_id.capacity() > 64
            || std::mem::size_of_val(&*frame.samples)
                > MAX_FRAME_BYTES.min(MAX_PCM_BYTES / self.capacity)
        {
            return Err(IngestError::MemoryLimit);
        }

        if self.frames.len() == self.capacity {
            let _ = self.frames.pop_front();
            self.evicted_total = self.evicted_total.saturating_add(1);
        }
        self.frames.push_back(frame);
        Ok(())
    }

    pub fn pop_oldest(&mut self) -> Option<VolatilePcmFrame> {
        self.frames.pop_front()
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn evicted_total(&self) -> u64 {
        self.evicted_total
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestMetrics {
    pub frames_emitted: u64,
    pub bytes_decoded: u64,
    pub discontinuities: u64,
    pub invalid_sample_frames: u64,
    pub queue_drops: u64,
    pub reconnect_attempts: u64,
    pub timeouts: u64,
}

/// Vendor-independent byte stream abstraction for synthetic and live backends.
pub trait StreamSource {
    fn read_chunk(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, IngestError>;
    fn reconnect(&mut self) -> Result<(), IngestError>;
}

/// Assembles byte chunks of up to one frame each into fixed-size, numerically validated Float32 PCM frames.
pub struct FrameAssembler {
    sensor_id: String,
    sample_rate_hz: u32,
    channels: u8,
    samples_per_frame: usize,
    bytes_per_frame: usize,
    pending: Vec<u8>,
    next_sequence: u64,
    epoch: Instant,
}

impl FrameAssembler {
    pub fn new(config: &IngestConfig) -> Result<Self, IngestError> {
        config.validate()?;
        let samples_per_frame = config.samples_per_frame()?;
        let bytes_per_frame = config.bytes_per_frame()?;
        Ok(Self {
            sensor_id: config.sensor_id.clone(),
            sample_rate_hz: config.sample_rate_hz,
            channels: config.channels,
            samples_per_frame,
            bytes_per_frame,
            pending: Vec::with_capacity(bytes_per_frame * 2),
            next_sequence: 0,
            epoch: Instant::now(),
        })
    }

    /// Discards any incomplete trailing bytes after a stream discontinuity or reconnect.
    pub fn reset_partial(&mut self) {
        self.pending.clear();
    }

    pub fn push_bytes(
        &mut self,
        chunk: &[u8],
        metrics: &mut IngestMetrics,
    ) -> Vec<Result<VolatilePcmFrame, IngestError>> {
        if chunk.len() > self.bytes_per_frame {
            return vec![Err(IngestError::InvalidLength {
                actual: chunk.len(),
                limit: self.bytes_per_frame,
            })];
        }
        let receipt = Utc::now();
        let elapsed_ns = u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.pending.extend_from_slice(chunk);
        let mut results = Vec::new();

        while self.pending.len() >= self.bytes_per_frame {
            let frame_bytes = &self.pending[..self.bytes_per_frame];
            let seq = self.next_sequence;
            self.next_sequence = self.next_sequence.saturating_add(1);

            let mut samples = Vec::with_capacity(self.samples_per_frame);
            let mut invalid_index = None;
            for (idx, word) in frame_bytes
                .as_chunks::<BYTES_PER_F32_SAMPLE>()
                .0
                .iter()
                .enumerate()
            {
                let value = f32::from_le_bytes([word[0], word[1], word[2], word[3]]);
                if !value.is_finite() {
                    invalid_index = Some(idx);
                    break;
                }
                samples.push(value);
            }

            self.pending.drain(..self.bytes_per_frame);
            if let Some(sample_index) = invalid_index {
                metrics.invalid_sample_frames = metrics.invalid_sample_frames.saturating_add(1);
                metrics.discontinuities = metrics.discontinuities.saturating_add(1);
                results.push(Err(IngestError::NonFiniteSample {
                    frame_seq: seq,
                    sample_index,
                }));
                continue;
            }

            metrics.bytes_decoded = metrics
                .bytes_decoded
                .saturating_add(self.bytes_per_frame as u64);

            results.push(Ok(VolatilePcmFrame {
                sensor_id: self.sensor_id.clone(),
                sequence_number: seq,
                host_receipt_monotonic_ns: elapsed_ns,
                host_receipt_utc: receipt,
                capture_timestamp_utc: None,
                sample_rate_hz: self.sample_rate_hz,
                channels: self.channels,
                samples: samples.into_boxed_slice(),
            }));
        }

        results
    }
}

/// Bounded-queue, reconnect-capable ingestion session for a single sensor stream.
pub struct IngestSession<S: StreamSource> {
    config: IngestConfig,
    source: S,
    assembler: FrameAssembler,
    sender: SyncSender<VolatilePcmFrame>,
    metrics: IngestMetrics,
    read_buf: Vec<u8>,
    attempts: u32,
    backoff: Duration,
    exhausted: bool,
}

impl<S: StreamSource> IngestSession<S> {
    pub fn new(
        config: IngestConfig,
        source: S,
    ) -> Result<(Self, Receiver<VolatilePcmFrame>), IngestError> {
        let assembler = FrameAssembler::new(&config)?;
        let bytes_per_frame = config.bytes_per_frame()?;
        let (sender, receiver) = sync_channel(config.queue_capacity);
        Ok((
            Self {
                attempts: 0,
                exhausted: false,
                backoff: config.reconnect_backoff_initial,
                config,
                source,
                assembler,
                sender,
                metrics: IngestMetrics::default(),
                read_buf: vec![0u8; bytes_per_frame],
            },
            receiver,
        ))
    }

    pub fn metrics(&self) -> &IngestMetrics {
        &self.metrics
    }

    /// Executes a single read-and-dispatch step, handling timeouts, EOF, and bounded reconnects.
    pub fn step(&mut self) -> Result<usize, IngestError> {
        if self.exhausted {
            return Err(IngestError::ReconnectExhausted {
                attempts: self.attempts,
            });
        }
        match self
            .source
            .read_chunk(&mut self.read_buf, self.config.read_timeout)
        {
            Ok(0) => {
                self.handle_discontinuity_and_reconnect(false)?;
                Ok(0)
            }
            Ok(n) => {
                if n > self.read_buf.len() {
                    self.assembler.reset_partial();
                    self.metrics.discontinuities = self.metrics.discontinuities.saturating_add(1);
                    return Err(IngestError::InvalidLength {
                        actual: n,
                        limit: self.read_buf.len(),
                    });
                }
                let mut emitted = 0usize;
                let outcomes = self
                    .assembler
                    .push_bytes(&self.read_buf[..n], &mut self.metrics);
                for outcome in outcomes {
                    let frame = match outcome {
                        Ok(f) => f,
                        Err(IngestError::NonFiniteSample { .. }) => continue,
                        Err(e) => return Err(e),
                    };
                    self.attempts = 0;
                    self.backoff = self.config.reconnect_backoff_initial;
                    match self.sender.try_send(frame) {
                        Ok(()) => {
                            self.metrics.frames_emitted =
                                self.metrics.frames_emitted.saturating_add(1);
                            emitted += 1;
                        }
                        Err(TrySendError::Full(_)) => {
                            self.metrics.queue_drops = self.metrics.queue_drops.saturating_add(1);
                            self.metrics.discontinuities =
                                self.metrics.discontinuities.saturating_add(1);
                        }
                        Err(TrySendError::Disconnected(_)) => {
                            return Err(IngestError::ReceiverDisconnected);
                        }
                    }
                }
                Ok(emitted)
            }
            Err(IngestError::Timeout) => {
                self.handle_discontinuity_and_reconnect(true)?;
                Ok(0)
            }
            Err(IngestError::Eof) | Err(IngestError::Io(_)) => {
                self.handle_discontinuity_and_reconnect(false)?;
                Ok(0)
            }
            Err(other) => Err(other),
        }
    }

    fn handle_discontinuity_and_reconnect(&mut self, is_timeout: bool) -> Result<(), IngestError> {
        self.assembler.reset_partial();
        self.metrics.discontinuities = self.metrics.discontinuities.saturating_add(1);
        if is_timeout {
            self.metrics.timeouts = self.metrics.timeouts.saturating_add(1);
        }

        while self.attempts < self.config.max_reconnect_attempts {
            self.attempts += 1;
            self.metrics.reconnect_attempts = self.metrics.reconnect_attempts.saturating_add(1);
            if !self.backoff.is_zero() {
                std::thread::sleep(self.backoff);
            }
            self.backoff = self
                .backoff
                .saturating_mul(2)
                .min(self.config.reconnect_backoff_max);
            match self.source.reconnect() {
                Ok(()) => return Ok(()),
                Err(IngestError::Io(_) | IngestError::Timeout | IngestError::Eof) => continue,
                Err(e) => return Err(e),
            }
        }
        self.exhausted = true;
        Err(IngestError::ReconnectExhausted {
            attempts: self.config.max_reconnect_attempts,
        })
    }
}

impl IngestSession<FfmpegProcessSource> {
    pub fn new_ffmpeg(
        config: IngestConfig,
        source: FfmpegProcessSource,
    ) -> Result<(Self, Receiver<VolatilePcmFrame>), IngestError> {
        source.validate_format(config.sample_rate_hz, config.channels)?;
        IngestSession::new(config, source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_48khz_config(queue_capacity: usize) -> IngestConfig {
        IngestConfig {
            sensor_id: "MIC-001".to_string(),
            sample_rate_hz: 48_000,
            channels: 1,
            frame_duration_ms: 20,
            queue_capacity,
            max_pcm_bytes: MAX_PCM_BYTES,
            read_timeout: Duration::from_millis(50),
            reconnect_backoff_initial: Duration::ZERO,
            reconnect_backoff_max: Duration::ZERO,
            max_reconnect_attempts: 3,
        }
    }

    enum ScriptEvent {
        Malformed,
        Bytes(Vec<u8>),
        Eof,
        Timeout,
    }

    struct ScriptedSource {
        events: VecDeque<ScriptEvent>,
        reconnect_results: VecDeque<Result<(), IngestError>>,
    }

    impl StreamSource for ScriptedSource {
        fn read_chunk(&mut self, buf: &mut [u8], _timeout: Duration) -> Result<usize, IngestError> {
            match self.events.pop_front() {
                Some(ScriptEvent::Malformed) => Ok(usize::MAX),
                Some(ScriptEvent::Bytes(bytes)) => {
                    let n = bytes.len().min(buf.len());
                    buf[..n].copy_from_slice(&bytes[..n]);
                    if bytes.len() > n {
                        self.events
                            .push_front(ScriptEvent::Bytes(bytes[n..].to_vec()));
                    }
                    Ok(n)
                }
                Some(ScriptEvent::Eof) | None => Err(IngestError::Eof),
                Some(ScriptEvent::Timeout) => Err(IngestError::Timeout),
            }
        }

        fn reconnect(&mut self) -> Result<(), IngestError> {
            self.reconnect_results
                .pop_front()
                .unwrap_or(Err(IngestError::Io("no reconnect scripted".to_string())))
        }
    }

    fn encode_f32_samples(samples: &[f32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn config_calculates_48khz_mono_20ms_frame_boundaries() {
        let cfg = reference_48khz_config(4);
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.samples_per_frame().unwrap(), 960);
        assert_eq!(cfg.bytes_per_frame().unwrap(), 3_840);
        // 60 seconds at 50 frames/sec = 3,000 frames = 11,520,000 bytes
        assert_eq!(cfg.bytes_per_frame().unwrap() * 3_000, 11_520_000);
    }

    #[test]
    fn frame_assembler_handles_partial_reads_and_exact_boundaries() {
        let cfg = IngestConfig {
            sample_rate_hz: 8_000,
            frame_duration_ms: 1,
            ..reference_48khz_config(4)
        };
        let mut assembler = FrameAssembler::new(&cfg).unwrap();
        let mut metrics = IngestMetrics::default();

        let raw = encode_f32_samples(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]);
        assert_eq!(raw.len(), 32);

        assert!(assembler.push_bytes(&raw[..3], &mut metrics).is_empty());
        assert!(assembler.push_bytes(&raw[3..13], &mut metrics).is_empty());
        let frames = assembler.push_bytes(&raw[13..], &mut metrics);

        assert_eq!(frames.len(), 1);
        let frame = frames[0].as_ref().unwrap();
        assert_eq!(frame.sequence_number, 0);
        assert_eq!(frame.samples.len(), 8);
        assert!(frame.capture_timestamp_utc.is_none());
        assert_eq!(metrics.bytes_decoded, 32);
    }

    #[test]
    fn rejects_nonfinite_samples_and_records_discontinuity() {
        let cfg = IngestConfig {
            sample_rate_hz: 8_000,
            frame_duration_ms: 1,
            ..reference_48khz_config(4)
        };
        let mut assembler = FrameAssembler::new(&cfg).unwrap();
        let mut metrics = IngestMetrics::default();

        let bad_nan = encode_f32_samples(&[0.0, 0.1, f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let bad_inf = encode_f32_samples(&[0.0, f32::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

        let r1 = assembler.push_bytes(&bad_nan, &mut metrics);
        assert_eq!(
            r1[0],
            Err(IngestError::NonFiniteSample {
                frame_seq: 0,
                sample_index: 2
            })
        );

        let r2 = assembler.push_bytes(&bad_inf, &mut metrics);
        assert_eq!(
            r2[0],
            Err(IngestError::NonFiniteSample {
                frame_seq: 1,
                sample_index: 1
            })
        );

        assert_eq!(metrics.invalid_sample_frames, 2);
        assert_eq!(metrics.discontinuities, 2);
        assert_eq!(metrics.bytes_decoded, 0);
    }

    #[test]
    fn handles_eof_and_reconnects_within_budget() {
        let cfg = IngestConfig {
            sample_rate_hz: 8_000,
            frame_duration_ms: 1,
            ..reference_48khz_config(4)
        };
        let frame_bytes = encode_f32_samples(&[0.25; 8]);
        let source = ScriptedSource {
            events: VecDeque::from([ScriptEvent::Eof, ScriptEvent::Bytes(frame_bytes)]),
            reconnect_results: VecDeque::from([Ok(())]),
        };
        let (mut session, rx) = IngestSession::new(cfg, source).unwrap();

        assert_eq!(session.step().unwrap(), 0);
        assert_eq!(session.step().unwrap(), 1);
        assert_eq!(session.metrics().discontinuities, 1);
        assert_eq!(session.metrics().reconnect_attempts, 1);
        assert_eq!(session.metrics().frames_emitted, 1);
        assert!(rx.try_recv().is_ok());
    }

    #[test]
    fn handles_timeout_and_exhausts_reconnects() {
        let cfg = IngestConfig {
            sample_rate_hz: 8_000,
            frame_duration_ms: 1,
            max_reconnect_attempts: 2,
            ..reference_48khz_config(4)
        };
        let source = ScriptedSource {
            events: VecDeque::from([ScriptEvent::Timeout]),
            reconnect_results: VecDeque::from([
                Err(IngestError::Io("refused".to_string())),
                Err(IngestError::Io("refused".to_string())),
            ]),
        };
        let (mut session, _rx) = IngestSession::new(cfg, source).unwrap();

        assert_eq!(
            session.step(),
            Err(IngestError::ReconnectExhausted { attempts: 2 })
        );
        assert_eq!(session.metrics().timeouts, 1);
        assert_eq!(session.metrics().reconnect_attempts, 2);
        assert_eq!(session.metrics().discontinuities, 1);
    }

    #[test]
    fn bounded_queue_drops_frames_without_blocking() {
        let cfg = IngestConfig {
            sample_rate_hz: 8_000,
            frame_duration_ms: 1,
            queue_capacity: 2,
            ..reference_48khz_config(2)
        };
        let frame_bytes = encode_f32_samples(&[0.5; 8]);
        let source = ScriptedSource {
            events: VecDeque::from([
                ScriptEvent::Bytes(frame_bytes.clone()),
                ScriptEvent::Bytes(frame_bytes.clone()),
                ScriptEvent::Bytes(frame_bytes.clone()),
                ScriptEvent::Bytes(frame_bytes),
            ]),
            reconnect_results: VecDeque::new(),
        };
        let (mut session, _rx) = IngestSession::new(cfg, source).unwrap();

        assert_eq!(session.step().unwrap(), 1);
        assert_eq!(session.step().unwrap(), 1);
        assert_eq!(session.step().unwrap(), 0);
        assert_eq!(session.step().unwrap(), 0);

        assert_eq!(session.metrics().frames_emitted, 2);
        assert_eq!(session.metrics().queue_drops, 2);
        assert_eq!(session.metrics().discontinuities, 2);
    }

    #[test]
    fn volatile_ring_buffer_bounds_memory_and_tracks_evictions() {
        let mut ring = VolatileRingBuffer::new(2).unwrap();
        let make_frame = |seq: u64| VolatilePcmFrame {
            sensor_id: "MIC-001".to_string(),
            sequence_number: seq,
            host_receipt_monotonic_ns: seq * 20_000_000,
            host_receipt_utc: Utc::now(),
            capture_timestamp_utc: None,
            sample_rate_hz: 48_000,
            channels: 1,
            samples: vec![0.0; 8].into_boxed_slice(),
        };

        ring.push(make_frame(0)).unwrap();
        ring.push(make_frame(1)).unwrap();
        ring.push(make_frame(2)).unwrap();

        assert_eq!(ring.len(), 2);
        assert_eq!(ring.evicted_total(), 1);
        assert_eq!(ring.pop_oldest().unwrap().sequence_number, 1);
        assert_eq!(ring.pop_oldest().unwrap().sequence_number, 2);
        assert!(ring.is_empty());
    }

    #[test]
    fn ffmpeg_config_redacts_credentials_in_debug_output() {
        let cfg = FfmpegSourceConfig {
            ffmpeg_binary: "ffmpeg".to_string(),
            stream_url: "rtsp://admin:supersecret@127.0.0.1:8554/cam1".to_string(),
            sample_rate_hz: 48_000,
            channels: 1,
        };
        let debug_str = format!("{cfg:?}");
        assert!(!debug_str.contains("supersecret"));
        assert!(debug_str.contains("<REDACTED>"));
    }
    fn scripted(
        events: Vec<ScriptEvent>,
    ) -> (IngestSession<ScriptedSource>, Receiver<VolatilePcmFrame>) {
        let cfg = IngestConfig {
            max_reconnect_attempts: 1,
            ..reference_48khz_config(1)
        };
        IngestSession::new(
            cfg,
            ScriptedSource {
                events: events.into(),
                reconnect_results: VecDeque::from([Ok(()), Ok(())]),
            },
        )
        .unwrap()
    }
    #[test]
    fn immediate_eof_exhausts_even_when_spawn_succeeds() {
        let (mut session, _rx) = scripted(vec![ScriptEvent::Eof, ScriptEvent::Eof]);
        assert_eq!(session.step(), Ok(0));
        for _ in 0..3 {
            assert_eq!(
                session.step(),
                Err(IngestError::ReconnectExhausted { attempts: 1 })
            );
        }
        assert_eq!(session.metrics().reconnect_attempts, 1);
    }
    #[test]
    fn partial_and_invalid_data_do_not_restore_retries() {
        for data in [vec![0; 3839], encode_f32_samples(&[f32::NAN; 960])] {
            let (mut session, _rx) = scripted(vec![
                ScriptEvent::Eof,
                ScriptEvent::Bytes(data),
                ScriptEvent::Eof,
            ]);
            assert_eq!(session.step(), Ok(0));
            assert_eq!(session.step(), Ok(0));
            assert_eq!(
                session.step(),
                Err(IngestError::ReconnectExhausted { attempts: 1 })
            );
            assert!(session.assembler.pending.is_empty());
        }
    }
    #[test]
    fn valid_progress_restores_budget_without_inventing_capture_time() {
        let (mut session, rx) = scripted(vec![
            ScriptEvent::Eof,
            ScriptEvent::Bytes(vec![0; 3840]),
            ScriptEvent::Eof,
        ]);
        let before = Utc::now();
        assert_eq!(session.step(), Ok(0));
        assert_eq!(session.step(), Ok(1));
        let frame = rx.try_recv().unwrap();
        assert!(frame.host_receipt_utc >= before);
        assert_eq!(frame.capture_timestamp_utc, None);
        assert_eq!(session.step(), Ok(0));
        assert_eq!(session.metrics().reconnect_attempts, 2);
    }
    #[test]
    fn malformed_count_is_rejected_before_slicing() {
        let (mut session, rx) = scripted(vec![ScriptEvent::Bytes(vec![1]), ScriptEvent::Malformed]);
        session.step().unwrap();
        assert_eq!(
            session.step(),
            Err(IngestError::InvalidLength {
                actual: usize::MAX,
                limit: 3840
            })
        );
        assert!(session.assembler.pending.is_empty());
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn oversized_input_cannot_grow_or_modify_pending() {
        let mut assembler = FrameAssembler::new(&reference_48khz_config(1)).unwrap();
        let mut metrics = IngestMetrics::default();
        assembler.push_bytes(&[1, 2], &mut metrics);
        let cap = assembler.pending.capacity();
        assert_eq!(
            assembler.push_bytes(&[0; 3841], &mut metrics),
            vec![Err(IngestError::InvalidLength {
                actual: 3841,
                limit: 3840
            })]
        );
        assert_eq!(assembler.pending, [1, 2]);
        assert_eq!(assembler.pending.capacity(), cap);
    }
    #[test]
    fn allocation_limits_precede_channel_and_buffer_creation() {
        let mut config = reference_48khz_config(1);
        config.max_pcm_bytes = 5 * 3840;
        assert_eq!(config.validate(), Ok(()));
        config.max_pcm_bytes -= 1;
        assert_eq!(config.validate(), Err(IngestError::MemoryLimit));
        for depth in [usize::MAX, MAX_QUEUE_DEPTH + 1, 100] {
            let cfg = IngestConfig {
                sample_rate_hz: 192000,
                channels: 8,
                frame_duration_ms: 1000,
                ..reference_48khz_config(depth)
            };
            let source = ScriptedSource {
                events: VecDeque::new(),
                reconnect_results: VecDeque::new(),
            };
            assert!(matches!(
                IngestSession::new(cfg, source),
                Err(IngestError::MemoryLimit)
            ));
        }
        assert!(VolatileRingBuffer::new(usize::MAX).is_err());
        let mut ring = VolatileRingBuffer::new(MAX_QUEUE_DEPTH).unwrap();
        let mut assembler = FrameAssembler::new(&IngestConfig {
            frame_duration_ms: 1000,
            ..reference_48khz_config(1)
        })
        .unwrap();
        let frame = assembler
            .push_bytes(&vec![0; 192000], &mut IngestMetrics::default())
            .pop()
            .unwrap()
            .unwrap();
        assert_eq!(ring.push(frame), Err(IngestError::MemoryLimit));
        assert!(ring.is_empty());
    }
}
