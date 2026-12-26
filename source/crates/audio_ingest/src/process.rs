use super::{IngestError, StreamSource};
use std::{
    fmt,
    io::{self, Read},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Configuration for the external FFmpeg / go2rtc transport adapter.
#[derive(Clone)]
pub struct FfmpegSourceConfig {
    pub ffmpeg_binary: String,
    pub stream_url: String,
    pub sample_rate_hz: u32,
    pub channels: u8,
}

impl fmt::Debug for FfmpegSourceConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FfmpegSourceConfig")
            .field("ffmpeg_binary", &self.ffmpeg_binary)
            .field("stream_url", &"<REDACTED>")
            .field("sample_rate_hz", &self.sample_rate_hz)
            .field("channels", &self.channels)
            .finish()
    }
}

impl FfmpegSourceConfig {
    fn validate(&self) -> Result<(), IngestError> {
        if self.stream_url.contains('@')
            || self.stream_url.contains('?')
            || self.stream_url.contains('#')
        {
            return Err(IngestError::InvalidConfig(
                "use a credential-free relay URL",
            ));
        }
        if !self.stream_url.starts_with("rtsp://127.0.0.1:")
            && !self.stream_url.starts_with("rtsp://localhost:")
        {
            return Err(IngestError::InvalidConfig(
                "stream URL must use a local relay alias",
            ));
        }
        Ok(())
    }

    pub fn build_args(&self) -> Vec<String> {
        vec![
            "-nostdin".to_string(),
            "-hide_banner".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            self.stream_url.clone(),
            "-vn".to_string(),
            "-ac".to_string(),
            self.channels.to_string(),
            "-ar".to_string(),
            self.sample_rate_hz.to_string(),
            "-f".to_string(),
            "f32le".to_string(),
            "pipe:1".to_string(),
        ]
    }
}

const REAP_LIMIT: Duration = Duration::from_millis(250);
fn io_error(e: io::Error) -> IngestError {
    IngestError::Io(e.to_string())
}

/// Unix socket stdout permits timed reads without a permanently blocked reader thread.
pub struct FfmpegProcessSource {
    config: FfmpegSourceConfig,
    child: Option<Child>,
    stdout: Option<UnixStream>,
}
impl FfmpegProcessSource {
    pub fn new(config: FfmpegSourceConfig) -> Self {
        Self {
            config,
            child: None,
            stdout: None,
        }
    }
    pub(crate) fn validate_format(
        &self,
        sample_rate_hz: u32,
        channels: u8,
    ) -> Result<(), IngestError> {
        self.config.validate()?;
        if self.config.sample_rate_hz != sample_rate_hz || self.config.channels != channels {
            return Err(IngestError::InvalidConfig(
                "decoder format must match ingest format",
            ));
        }
        Ok(())
    }
    fn spawn(&mut self) -> Result<(), IngestError> {
        // Command-line arguments are visible to other processes. Use a relay alias.
        self.config.validate()?;
        let mut command = Command::new(&self.config.ffmpeg_binary);
        command.args(self.config.build_args());
        self.start(command)
    }
    fn start(&mut self, mut command: Command) -> Result<(), IngestError> {
        self.stop()?;
        let (reader, writer) = UnixStream::pair().map_err(io_error)?;
        let child = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::from(OwnedFd::from(writer)))
            .spawn()
            .map_err(io_error)?;
        self.child = Some(child);
        self.stdout = Some(reader);
        Ok(())
    }
    /// Retain ownership on cleanup failure. Never replace an unreaped child.
    pub fn stop(&mut self) -> Result<(), IngestError> {
        self.stdout = None;
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };
        let start = Instant::now();
        let _ = child.kill();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    self.child = None;
                    return Ok(());
                }
                Ok(None) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Err(IngestError::Cleanup),
            }
            let remaining = REAP_LIMIT.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Err(IngestError::Cleanup);
            }
            thread::sleep(remaining.min(Duration::from_millis(2)));
        }
    }
    fn read_until(
        stream: &mut UnixStream,
        buf: &mut [u8],
        start: Instant,
        timeout: Duration,
    ) -> Result<usize, IngestError> {
        loop {
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(IngestError::Timeout);
            }
            stream.set_read_timeout(Some(left)).map_err(io_error)?;
            match stream.read(buf) {
                _ if start.elapsed() >= timeout => return Err(IngestError::Timeout),
                Ok(0) => return Err(IngestError::Eof),
                Ok(n) => return Ok(n),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted
                            | io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                    ) =>
                {
                    continue
                }
                Err(e) => return Err(io_error(e)),
            }
        }
    }
}
impl Drop for FfmpegProcessSource {
    fn drop(&mut self) {
        // Child::drop synchronously waits after kill. This avoids detached reapers,
        // at the cost of allowing Drop to block if the operating system cannot reap.
        let _ = self.stop();
    }
}
impl StreamSource for FfmpegProcessSource {
    fn read_chunk(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, IngestError> {
        if buf.is_empty() {
            return Err(IngestError::InvalidConfig("empty read buffer"));
        }
        let start = Instant::now();
        if self.stdout.is_none() {
            self.spawn()?;
        }
        let stream = self.stdout.as_mut().ok_or(IngestError::Cleanup)?;
        let result = Self::read_until(stream, buf, start, timeout);
        if result.is_err() {
            self.stop()?;
        }
        result
    }
    fn reconnect(&mut self) -> Result<(), IngestError> {
        self.spawn()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IngestConfig, IngestSession, MAX_PCM_BYTES};
    use std::time::Duration as TestDuration;
    fn fixture() -> FfmpegProcessSource {
        FfmpegProcessSource::new(FfmpegSourceConfig {
            ffmpeg_binary: "ffmpeg".into(),
            stream_url: String::new(),
            sample_rate_hz: 48000,
            channels: 1,
        })
    }
    #[test]
    fn rejects_inline_credentials_before_spawn() {
        let mut source = fixture();
        source.config.stream_url = "rtsp://user:password@localhost/stream".into();
        assert!(matches!(
            source.reconnect(),
            Err(IngestError::InvalidConfig(_))
        ));
        assert!(source.child.is_none());
    }
    #[test]
    fn rejects_secret_bearing_url_components_before_spawn() {
        for suffix in ["?token=synthetic", "#synthetic", "/cam?auth=synthetic"] {
            let mut source = fixture();
            source.config.stream_url = format!("rtsp://127.0.0.1:8554{suffix}");
            assert!(matches!(
                source.reconnect(),
                Err(IngestError::InvalidConfig(_))
            ));
            assert!(source.child.is_none());
        }
    }
    #[test]
    fn rejects_non_loopback_relay_url_before_spawn() {
        let mut source = fixture();
        source.config.stream_url = "rtsp://192.0.2.10:8554/camera".into();
        assert!(matches!(
            source.reconnect(),
            Err(IngestError::InvalidConfig(_))
        ));
        assert!(source.child.is_none());
    }
    #[test]
    fn rejects_decoder_session_format_mismatch() {
        for (rate, channels) in [(44_100, 1), (48_000, 2)] {
            let source = FfmpegProcessSource::new(FfmpegSourceConfig {
                ffmpeg_binary: "ffmpeg".into(),
                stream_url: "rtsp://127.0.0.1:8554/camera".into(),
                sample_rate_hz: rate,
                channels,
            });
            let config = IngestConfig {
                sensor_id: "MIC-001".into(),
                sample_rate_hz: 48_000,
                channels: 1,
                frame_duration_ms: 20,
                queue_capacity: 1,
                max_pcm_bytes: MAX_PCM_BYTES,
                read_timeout: TestDuration::from_secs(1),
                reconnect_backoff_initial: TestDuration::ZERO,
                reconnect_backoff_max: TestDuration::ZERO,
                max_reconnect_attempts: 1,
            };
            assert!(matches!(
                IngestSession::new_ffmpeg(config, source),
                Err(IngestError::InvalidConfig(_))
            ));
        }
    }
    #[test]
    fn stalled_subprocess_times_out_and_is_reaped() {
        let mut source = fixture();
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "printf x; exec sleep 10"]);
        source.start(cmd).unwrap();
        let mut buf = [0; 1];
        assert_eq!(source.read_chunk(&mut buf, Duration::from_secs(2)), Ok(1));
        let start = Instant::now();
        let timeout = Duration::from_millis(40);
        assert_eq!(
            source.read_chunk(&mut buf, timeout),
            Err(IngestError::Timeout)
        );
        assert!(start.elapsed() >= timeout && start.elapsed() < Duration::from_secs(2));
        assert!(source.child.is_none() && source.stdout.is_none());
        source.stop().unwrap();
    }
    #[test]
    fn process_eof_closes_socket_and_reaps() {
        let mut source = fixture();
        source.start(Command::new("true")).unwrap();
        assert_eq!(
            source.read_chunk(&mut [0; 4], Duration::from_secs(2)),
            Err(IngestError::Eof)
        );
        assert!(source.child.is_none() && source.stdout.is_none());
    }
    #[test]
    #[ignore = "requires FFmpeg with lavfi"]
    fn real_ffmpeg_decodes_synthetic_silence() {
        let mut source = fixture();
        let mut cmd = Command::new("ffmpeg");
        source.config.stream_url = "anullsrc=r=48000:cl=mono:d=0.02".into();
        cmd.args(["-f", "lavfi"]).args(source.config.build_args());
        source.start(cmd).unwrap();
        let mut bytes = [1; 3840];
        let mut used = 0;
        while used < bytes.len() {
            used += source
                .read_chunk(&mut bytes[used..], Duration::from_secs(2))
                .unwrap();
        }
        assert_eq!(bytes, [0; 3840]);
        assert_eq!(
            source.read_chunk(&mut bytes, Duration::from_secs(2)),
            Err(IngestError::Eof)
        );
    }
}
