//! Capture runtime: drives the core voice session from a global hotkey and a
//! cpal microphone stream, feeding the HUD via `dispatch_session_event`.
//!
//! Recognition and text insertion are out of scope here; a completed capture is
//! handed to [`on_segment_captured`] as a seam for the next change.

use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use nyvox_core::audio::{normalize_to_canonical_audio, BoundedAudioBuffer, CapturedAudioFormat};
use nyvox_core::diagnostics::sanitize_endpoint_host;
use nyvox_core::session::{CaptureLimits, CoreVoiceCaptureSession, VoiceCaptureSession};
use nyvox_core::settings::{ActivationMode, CaptureLimitSettings};
use nyvox_core::types::{AudioSegment, SegmentId, SessionId, StableErrorCode};
use nyvox_core::vad::{rms_dbfs, EnergyVoiceActivityDetector, VoiceActivityDetector};
use tauri::AppHandle;

use crate::{dispatch_session_event, load_settings, SessionEventPayload};

/// HUD audio-level emit cadence (throttle).
const LEVEL_CADENCE: Duration = Duration::from_millis(60);
/// dBFS window mapped to a 0..1 HUD level.
const LEVEL_FLOOR_DBFS: f32 = -60.0;

/// Commands the capture worker thread consumes. Sent by the hotkey handler, the
/// cancel command, and the cpal callback (audio frames).
///
/// `Pressed`/`Released` are the **hotkey abstraction seam**: the worker is
/// agnostic to *how* the hotkey is detected. Today a chord global shortcut feeds
/// these; a future "hold right Option" CGEvent-tap source would feed the exact
/// same two intents into this channel — a new producer, not an architecture change.
/// Activation-mode logic (push-to-talk vs toggle) lives in the worker, not the source.
pub enum CaptureCommand {
    /// Hotkey pressed (down).
    Pressed,
    /// Hotkey released (up).
    Released,
    /// Cancel the active session (e.g., HUD cancel button).
    Cancel,
    /// A buffer of interleaved device samples converted to i16.
    Frame {
        samples: Vec<i16>,
        format: CapturedAudioFormat,
    },
}

/// Map a dBFS reading to a 0..1 level for the HUD waveform.
fn normalize_level(dbfs: f32) -> f32 {
    ((dbfs - LEVEL_FLOOR_DBFS) / -LEVEL_FLOOR_DBFS).clamp(0.0, 1.0)
}

/// HUD state for a terminal completion: captured speech vs silence-only.
fn terminal_hud_state(captured: bool) -> &'static str {
    if captured {
        "success"
    } else {
        "empty"
    }
}

fn to_capture_limits(s: &CaptureLimitSettings) -> CaptureLimits {
    CaptureLimits {
        min_recording: s.min_recording,
        max_recording: s.max_recording,
        pre_roll: s.pre_roll,
        post_roll: s.post_roll,
        audio_level_cadence: LEVEL_CADENCE,
    }
}

/// Seam for the next change: hand a completed capture to recognition. For now it
/// only records the captured duration so the milestone is verifiable.
fn on_segment_captured(segment: &AudioSegment) {
    eprintln!(
        "[capture] segment ready: {} samples, {:?} (recognition not yet wired)",
        segment.pcm_i16.len(),
        segment.duration
    );
}

/// Spawn the capture worker thread and return a sender for control commands.
pub fn start_capture_worker(app: &AppHandle) -> Sender<CaptureCommand> {
    let (tx, rx) = std::sync::mpsc::channel::<CaptureCommand>();
    let frame_tx = tx.clone();
    let app = app.clone();
    std::thread::spawn(move || run_worker(app, rx, frame_tx));
    tx
}

fn run_worker(app: AppHandle, rx: Receiver<CaptureCommand>, frame_tx: Sender<CaptureCommand>) {
    let mut worker = Worker::new(app, frame_tx);
    while let Ok(cmd) = rx.recv() {
        match cmd {
            CaptureCommand::Pressed => worker.on_pressed(),
            CaptureCommand::Released => worker.on_released(),
            CaptureCommand::Cancel => worker.on_cancel(),
            CaptureCommand::Frame { samples, format } => worker.on_frame(&samples, format),
        }
    }
}

struct Worker {
    app: AppHandle,
    frame_tx: Sender<CaptureCommand>,
    session: CoreVoiceCaptureSession,
    buffer: BoundedAudioBuffer,
    vad: EnergyVoiceActivityDetector,
    stream: Option<cpal::Stream>,
    mode: ActivationMode,
    recording: bool,
    endpoint_host: String,
    last_level: Instant,
    seq: u64,
    next_session_id: u64,
    next_segment_id: u64,
}

impl Worker {
    fn new(app: AppHandle, frame_tx: Sender<CaptureCommand>) -> Self {
        Self {
            app,
            frame_tx,
            session: CoreVoiceCaptureSession::new(SessionId(0)),
            buffer: BoundedAudioBuffer::default(),
            vad: EnergyVoiceActivityDetector::default(),
            stream: None,
            mode: ActivationMode::PushToTalk,
            recording: false,
            endpoint_host: String::new(),
            last_level: Instant::now(),
            seq: 0,
            next_session_id: 1,
            next_segment_id: 1,
        }
    }

    fn on_pressed(&mut self) {
        if self.recording {
            if self.mode == ActivationMode::Toggle {
                self.stop_recording();
            }
            return;
        }
        self.begin_recording();
    }

    fn on_released(&mut self) {
        if self.recording && self.mode == ActivationMode::PushToTalk {
            self.stop_recording();
        }
    }

    fn on_cancel(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.stream = None;
        let _ = self.session.cancel();
        self.dispatch(self.payload("state-transition", "cancelled"));
    }

    fn on_frame(&mut self, samples: &[i16], format: CapturedAudioFormat) {
        if !self.recording {
            return;
        }
        let canonical = match normalize_to_canonical_audio(SegmentId(0), samples, format) {
            Ok(segment) => segment,
            Err(_) => return,
        };
        self.buffer.push_samples(&canonical.pcm_i16);

        let now = Instant::now();
        if now.duration_since(self.last_level) >= LEVEL_CADENCE {
            self.last_level = now;
            let level = normalize_level(rms_dbfs(&canonical.pcm_i16));
            let _ = self
                .session
                .emit_audio_level(level, self.buffer.total_recorded_duration());
            let mut payload = self.payload("audio-level", "recording");
            payload.normalized_level = Some(level);
            self.dispatch(payload);
        }

        if self.buffer.has_reached_max_recording() {
            self.stop_recording();
        }
    }

    fn begin_recording(&mut self) {
        let settings = load_settings(&self.app);
        self.mode = settings.activation_mode;
        self.endpoint_host = sanitize_endpoint_host(&settings.endpoint_base_url);
        self.session = CoreVoiceCaptureSession::new(SessionId(self.next_session_id));
        self.next_session_id += 1;
        self.session.set_activation_mode(self.mode);
        self.buffer = BoundedAudioBuffer::new(to_capture_limits(&settings.capture_limits));

        match open_input_stream(self.frame_tx.clone()) {
            Ok(stream) => {
                self.stream = Some(stream);
                let _ = VoiceCaptureSession::start(&mut self.session);
                self.recording = true;
                self.last_level = Instant::now();
                let mut payload = self.payload("state-transition", "recording");
                payload.endpoint_host = Some(self.endpoint_host.clone());
                self.dispatch(payload);
            }
            Err(code) => self.dispatch_failure(code),
        }
    }

    fn stop_recording(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.stream = None;

        let total = self.buffer.total_recorded_duration();
        let segment =
            self.buffer
                .segment_with_context(SegmentId(self.next_segment_id), Duration::ZERO, total);
        self.next_segment_id += 1;

        let activity = self.vad.detect(&segment);
        if activity.is_speech {
            let _ = self.session.stop();
            self.dispatch(self.payload("state-transition", "recognizing"));
            on_segment_captured(&segment);
            let _ = self.session.complete();
            self.dispatch(self.payload("state-transition", terminal_hud_state(true)));
        } else {
            let _ = self.session.complete_silence_only();
            self.dispatch(self.payload("state-transition", terminal_hud_state(false)));
        }
    }

    fn dispatch_failure(&mut self, code: StableErrorCode) {
        let mut payload = self.payload("diagnostics", "failed-with-text");
        payload.error_code = Some(format!("{code:?}"));
        self.dispatch(payload);
    }

    fn payload(&self, kind: &str, hud_state: &str) -> SessionEventPayload {
        SessionEventPayload {
            sequence: 0,
            kind: kind.to_owned(),
            hud_state: hud_state.to_owned(),
            text: None,
            normalized_level: None,
            error_code: None,
            endpoint_host: None,
            dropped_audio_level_events: self.session.dropped_audio_level_events(),
        }
    }

    fn dispatch(&mut self, mut payload: SessionEventPayload) {
        self.seq += 1;
        payload.sequence = self.seq;
        dispatch_session_event(&self.app, payload);
    }
}

/// Open the default input device and start a stream that forwards i16 frames.
fn open_input_stream(tx: Sender<CaptureCommand>) -> Result<cpal::Stream, StableErrorCode> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or(StableErrorCode::DeviceUnavailable)?;
    let supported = device
        .default_input_config()
        .map_err(|_| StableErrorCode::DeviceUnavailable)?;

    let sample_format = supported.sample_format();
    let format = CapturedAudioFormat {
        sample_rate_hz: supported.sample_rate(),
        channels: supported.channels(),
    };
    let config: cpal::StreamConfig = supported.into();

    let stream = match sample_format {
        SampleFormat::I16 => build_stream::<i16>(&device, &config, format, tx),
        SampleFormat::I32 => build_stream::<i32>(&device, &config, format, tx),
        SampleFormat::I8 => build_stream::<i8>(&device, &config, format, tx),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, format, tx),
        SampleFormat::F32 => build_stream::<f32>(&device, &config, format, tx),
        _ => return Err(StableErrorCode::UnsupportedAudioFormat),
    }
    // A build failure on first capture is most often a denied microphone TCC grant.
    .map_err(|_| StableErrorCode::PermissionMicrophoneMissing)?;

    stream
        .play()
        .map_err(|_| StableErrorCode::DeviceUnavailable)?;
    Ok(stream)
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    format: CapturedAudioFormat,
    tx: Sender<CaptureCommand>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    i16: FromSample<T>,
{
    device.build_input_stream::<T, _, _>(
        config,
        move |data: &[T], _| {
            let samples: Vec<i16> = data.iter().map(|&s| i16::from_sample(s)).collect();
            let _ = tx.send(CaptureCommand::Frame { samples, format });
        },
        |err| eprintln!("[capture] input stream error: {err}"),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_normalization_clamps_and_orders() {
        assert_eq!(normalize_level(0.0), 1.0);
        assert_eq!(normalize_level(LEVEL_FLOOR_DBFS), 0.0);
        assert_eq!(normalize_level(-120.0), 0.0);
        let quiet = normalize_level(-50.0);
        let loud = normalize_level(-10.0);
        assert!(loud > quiet);
        assert!((0.0..=1.0).contains(&quiet));
    }

    #[test]
    fn terminal_state_maps_capture_vs_silence() {
        assert_eq!(terminal_hud_state(true), "success");
        assert_eq!(terminal_hud_state(false), "empty");
    }

    #[test]
    fn capture_limits_carry_over_from_settings() {
        let settings = CaptureLimitSettings::default();
        let limits = to_capture_limits(&settings);
        assert_eq!(limits.min_recording, settings.min_recording);
        assert_eq!(limits.max_recording, settings.max_recording);
        assert_eq!(limits.pre_roll, settings.pre_roll);
        assert_eq!(limits.post_roll, settings.post_roll);
    }
}
