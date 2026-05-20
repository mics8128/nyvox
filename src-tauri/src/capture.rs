//! Capture runtime: drives the core voice session from a global hotkey and a
//! cpal microphone stream, feeding the HUD via `dispatch_session_event`.
//!
//! Recognition and text insertion are out of scope here; a completed capture is
//! handed to [`on_segment_captured`] as a seam for the next change.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use nyvox_core::audio::{
    normalize_to_canonical_audio, BoundedAudioBuffer, CapturedAudioFormat, StreamingLinearResampler,
};
use nyvox_core::diagnostics::sanitize_endpoint_host;
use nyvox_core::engine::{
    RealtimeAudioFrame, RealtimeRecognitionEngine, RealtimeRecognitionOptions,
    RealtimeTranscriptEvent, RealtimeTranscriptionSession,
};
use nyvox_core::insertion::{
    output_mode_for_focus, FocusTarget, InsertionRequest, InsertionStatus, TextInsertionAdapter,
};
use nyvox_core::post_processing::{BasicTextPostProcessor, TextPostProcessor, TextProfile};
use nyvox_core::session::{
    CaptureLimits, CoreVoiceCaptureSession, VoiceCaptureSession, DEFAULT_FINAL_CAPTURE_TAIL,
};
use nyvox_core::settings::{ActivationMode, CaptureLimitSettings, DetectedCapability};
use nyvox_core::types::{
    AudioSegment, RecognitionOptions, SegmentId, SessionId, StableErrorCode, TranscriptResult,
};
use nyvox_core::vad::{rms_dbfs, EnergyVoiceActivityDetector, VoiceActivityDetector};
use nyvox_engine_openai::OpenAiCompatibleEngine;
use tauri::{AppHandle, Manager};

use crate::{
    build_engine_config, connection_message, current_credential, dispatch_session_event,
    load_settings, platform, take_warmed_realtime_session, SessionEventPayload,
};

/// HUD audio-level emit cadence (throttle).
const LEVEL_CADENCE: Duration = Duration::from_millis(60);
/// dBFS window mapped to a 0..1 HUD level.
const LEVEL_FLOOR_DBFS: f32 = -60.0;
/// Realtime append queue budget. At 20-60 ms audio callbacks this leaves enough
/// room for cold websocket setup without allowing hidden multi-second lag.
const REALTIME_QUEUE_CAPACITY: usize = 64;
/// Bounded microphone frame ingress. The callback drops late frames instead of
/// growing unbounded latency when the worker cannot keep up.
const CAPTURE_FRAME_QUEUE_CAPACITY: usize = 128;
/// HUD partial transcript cadence cap for provider delta bursts.
const PARTIAL_CADENCE: Duration = Duration::from_millis(100);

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
    TailElapsed {
        session_id: u64,
    },
    /// The realtime recognition worker hit a recoverable transport failure and
    /// is deferring to the capture worker so the buffered audio can be recognized
    /// over the batch path. Carries the stable code for diagnostics only — no
    /// terminal HUD failure has been emitted.
    RealtimeFailed {
        code: StableErrorCode,
    },
}

struct CaptureFrame {
    samples: Vec<i16>,
    format: CapturedAudioFormat,
    enqueue_elapsed: Duration,
}

#[derive(Default)]
struct CaptureIngressDiagnostics {
    dropped_frames: AtomicU64,
}

enum RealtimeCaptureCommand {
    Frame {
        samples: Vec<i16>,
        format: CapturedAudioFormat,
        capture_time: Duration,
    },
    Commit,
    Cancel,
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

/// Non-empty trimmed recognition prompt, or None so the provider receives none.
fn prompt_option(settings: &nyvox_core::settings::VoiceInputSettings) -> Option<String> {
    let trimmed = settings.prompt.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Whether a realtime recognition failure is worth retrying over the batch path.
///
/// Terminal failures share the batch path's preconditions (configuration,
/// credential) or its provider verdict (auth/quota/rate/compatibility), so a
/// batch retry would only delay the same error and rob the user of the accurate
/// message. Everything else — disconnects, protocol errors, timeouts,
/// backpressure, transport unavailability — is a transport-layer fault the batch
/// path can recover from using the already-buffered audio.
fn realtime_failure_is_recoverable(code: StableErrorCode) -> bool {
    !matches!(
        code,
        StableErrorCode::ConfigurationMissing
            | StableErrorCode::CredentialMissing
            | StableErrorCode::CredentialStorageUnavailable
            | StableErrorCode::ProviderAuthFailed
            | StableErrorCode::ProviderQuotaExhausted
            | StableErrorCode::ProviderRateLimited
            | StableErrorCode::ProviderIncompatible
    )
}

/// What to do with a realtime worker failure. Kept pure (no side effects) so the
/// routing contract is unit-testable without a Tauri `AppHandle`.
#[derive(Debug, PartialEq, Eq)]
enum RealtimeFailureAction {
    /// Session superseded/cancelled (`recognition_gen` moved on): drop silently so
    /// a stale failure never reaches the HUD and no second terminal outcome runs.
    Drop,
    /// Recoverable: defer to the capture worker for batch recognition. No terminal
    /// HUD state is written here.
    Defer(StableErrorCode),
    /// Non-recoverable: surface the recovery card directly.
    Fail(StableErrorCode),
}

fn decide_realtime_failure(
    code: StableErrorCode,
    gen: u64,
    current_gen: u64,
) -> RealtimeFailureAction {
    if current_gen != gen {
        RealtimeFailureAction::Drop
    } else if realtime_failure_is_recoverable(code) {
        RealtimeFailureAction::Defer(code)
    } else {
        RealtimeFailureAction::Fail(code)
    }
}

/// Terminal-or-defer decision for a realtime worker failure. A recoverable
/// failure is handed back to the capture [`Worker`] (which recognizes the
/// buffered audio over the batch path) *without* writing a terminal HUD state; a
/// non-recoverable failure surfaces the recovery card directly. Either way, a
/// session that has been superseded/cancelled (`recognition_gen` moved on) is
/// dropped silently so a stale failure never reaches the HUD.
fn fail_or_defer(
    app: &AppHandle,
    control_tx: &Sender<CaptureCommand>,
    code: StableErrorCode,
    recognition_gen: &Arc<AtomicU64>,
    gen: u64,
) {
    match decide_realtime_failure(code, gen, recognition_gen.load(Ordering::SeqCst)) {
        RealtimeFailureAction::Drop => {}
        RealtimeFailureAction::Defer(code) => {
            let _ = control_tx.send(CaptureCommand::RealtimeFailed { code });
        }
        RealtimeFailureAction::Fail(code) => emit_failure(app, code, ""),
    }
}

fn duration_percentile(samples: &VecDeque<Duration>, percentile: f64) -> Option<Duration> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted: Vec<Duration> = samples.iter().copied().collect();
    sorted.sort_unstable();
    let index = ((sorted.len() - 1) as f64 * percentile).ceil() as usize;
    sorted.get(index).copied()
}

fn to_capture_limits(s: &CaptureLimitSettings) -> CaptureLimits {
    CaptureLimits {
        min_recording: s.min_recording,
        max_recording: s.max_recording,
        pre_roll: s.pre_roll,
        post_roll: s.post_roll,
        final_capture_tail: DEFAULT_FINAL_CAPTURE_TAIL,
        audio_level_cadence: LEVEL_CADENCE,
    }
}

/// Transcribe a completed capture off the worker thread. `gen` is the value of
/// `recognition_gen` captured at spawn time; if it changes (cancel / new session)
/// the result is discarded so a stale recognition never updates the HUD.
fn spawn_recognition(
    app: AppHandle,
    segment: AudioSegment,
    gen: u64,
    recognition_gen: Arc<AtomicU64>,
) {
    std::thread::spawn(move || run_recognition(app, segment, gen, recognition_gen));
}

fn run_recognition(
    app: AppHandle,
    segment: AudioSegment,
    gen: u64,
    recognition_gen: Arc<AtomicU64>,
) {
    let valid = |rg: &Arc<AtomicU64>| rg.load(Ordering::SeqCst) == gen;

    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        if valid(&recognition_gen) {
            emit_failure(&app, StableErrorCode::ConfigurationMissing, "");
        }
        return;
    }
    let Some(credential) = current_credential(&app) else {
        if valid(&recognition_gen) {
            emit_failure(&app, StableErrorCode::CredentialMissing, "");
        }
        return;
    };

    let engine = match OpenAiCompatibleEngine::new(build_engine_config(&settings, &credential)) {
        Ok(engine) => engine,
        Err(code) => {
            if valid(&recognition_gen) {
                emit_failure(&app, code, "");
            }
            return;
        }
    };
    let options = RecognitionOptions {
        language_preference: settings.language,
        model: None,
        prompt: prompt_option(&settings),
        partial_transcripts: settings.partial_transcripts,
    };

    let mut last_partial = String::new();
    let streamed = {
        let app_cb = app.clone();
        let rg_cb = recognition_gen.clone();
        let last = &mut last_partial;
        engine.transcribe_stream_required(&segment, &options, &mut move |tr: TranscriptResult| {
            if rg_cb.load(Ordering::SeqCst) == gen {
                *last = tr.text.clone();
                emit_partial(&app_cb, tr.text);
            }
        })
    };

    let result = streamed;

    if !valid(&recognition_gen) {
        return;
    }

    match result {
        Ok(transcript) => {
            handle_final_text(&app, &settings, &transcript.text, &recognition_gen, gen);
        }
        Err(code) => emit_failure(&app, code, &last_partial),
    }
    eprintln!("[recognition] diagnostics: {:?}", engine.diagnostics());
}

fn spawn_realtime_recognition(
    app: AppHandle,
    control_tx: Sender<CaptureCommand>,
    gen: u64,
    recognition_gen: Arc<AtomicU64>,
    warm_session: Option<Box<dyn RealtimeTranscriptionSession + Send>>,
) -> SyncSender<RealtimeCaptureCommand> {
    let (tx, rx) = std::sync::mpsc::sync_channel(REALTIME_QUEUE_CAPACITY);
    std::thread::spawn(move || {
        run_realtime_recognition(app, control_tx, rx, gen, recognition_gen, warm_session)
    });
    tx
}

fn run_realtime_recognition(
    app: AppHandle,
    control_tx: Sender<CaptureCommand>,
    rx: Receiver<RealtimeCaptureCommand>,
    gen: u64,
    recognition_gen: Arc<AtomicU64>,
    warm_session: Option<Box<dyn RealtimeTranscriptionSession + Send>>,
) {
    let valid = |rg: &Arc<AtomicU64>| rg.load(Ordering::SeqCst) == gen;
    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        fail_or_defer(
            &app,
            &control_tx,
            StableErrorCode::ConfigurationMissing,
            &recognition_gen,
            gen,
        );
        return;
    }
    let Some(credential) = current_credential(&app) else {
        fail_or_defer(
            &app,
            &control_tx,
            StableErrorCode::CredentialMissing,
            &recognition_gen,
            gen,
        );
        return;
    };
    let config = build_engine_config(&settings, &credential);
    let recognition_options = RecognitionOptions {
        language_preference: settings.language,
        model: None,
        prompt: prompt_option(&settings),
        partial_transcripts: settings.partial_transcripts,
    };
    let realtime_model = match config.realtime_model(&recognition_options) {
        Ok(model) => model,
        Err(code) => {
            fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
            return;
        }
    };
    let realtime_options = RealtimeRecognitionOptions::from_recognition_options(
        &recognition_options,
        settings.model.clone(),
        realtime_model,
    );
    let mut session = if let Some(session) = warm_session {
        session
    } else {
        let engine = match OpenAiCompatibleEngine::new(config) {
            Ok(engine) => engine,
            Err(code) => {
                fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                return;
            }
        };
        match engine.open_realtime_session(&realtime_options) {
            Ok(session) => session,
            Err(code) => {
                fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                return;
            }
        }
    };
    let mut resampler: Option<StreamingLinearResampler> = None;
    let mut committed_item: Option<String> = None;
    let mut partials = PartialTranscriptCoalescer::new(PARTIAL_CADENCE);

    while let Ok(command) = rx.recv() {
        if !valid(&recognition_gen) {
            let _ = session.close();
            return;
        }
        match command {
            RealtimeCaptureCommand::Frame {
                samples,
                format,
                capture_time,
            } => {
                if resampler
                    .as_ref()
                    .map(|r| r.target_format().sample_rate_hz)
                    .is_none()
                {
                    resampler = StreamingLinearResampler::new(format, 24_000, 1).ok();
                }
                let Some(resampler) = resampler.as_mut() else {
                    continue;
                };
                let Ok(pcm_i16) = resampler.process(&samples) else {
                    continue;
                };
                if pcm_i16.is_empty() {
                    continue;
                }
                if let Err(code) = session.append_audio(RealtimeAudioFrame {
                    pcm_i16,
                    format: resampler.target_format(),
                    capture_time,
                }) {
                    let _ = session.close();
                    fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                    return;
                }
                loop {
                    match session.poll_event(Duration::ZERO) {
                        Ok(Some(event)) => match handle_realtime_event(
                            &app,
                            &settings,
                            event,
                            &mut committed_item,
                            &mut partials,
                            &recognition_gen,
                            gen,
                        ) {
                            RealtimeEventOutcome::Continue => {}
                            RealtimeEventOutcome::Finished => {
                                let _ = session.close();
                                return;
                            }
                            RealtimeEventOutcome::Failed(code) => {
                                let _ = session.close();
                                fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                                return;
                            }
                        },
                        Ok(None) => break,
                        Err(code) => {
                            let _ = session.close();
                            fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                            return;
                        }
                    }
                }
            }
            RealtimeCaptureCommand::Commit => {
                if let Err(code) = session.commit() {
                    let _ = session.close();
                    fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                    return;
                }
                loop {
                    match session.next_event() {
                        Ok(Some(event)) => match handle_realtime_event(
                            &app,
                            &settings,
                            event,
                            &mut committed_item,
                            &mut partials,
                            &recognition_gen,
                            gen,
                        ) {
                            RealtimeEventOutcome::Continue => {}
                            RealtimeEventOutcome::Finished => {
                                let _ = session.close();
                                return;
                            }
                            RealtimeEventOutcome::Failed(code) => {
                                let _ = session.close();
                                fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                                return;
                            }
                        },
                        Ok(None) => {
                            let _ = session.close();
                            fail_or_defer(
                                &app,
                                &control_tx,
                                StableErrorCode::RealtimeProtocolError,
                                &recognition_gen,
                                gen,
                            );
                            return;
                        }
                        Err(code) => {
                            let _ = session.close();
                            fail_or_defer(&app, &control_tx, code, &recognition_gen, gen);
                            return;
                        }
                    }
                }
            }
            RealtimeCaptureCommand::Cancel => {
                let _ = session.close();
                return;
            }
        }
    }
    let _ = session.close();
}

enum RealtimeEventOutcome {
    Continue,
    Finished,
    /// A recoverable transport/protocol fault. The caller decides whether to
    /// defer to the batch path or surface a terminal failure via [`fail_or_defer`];
    /// this handler never writes a terminal HUD state itself.
    Failed(StableErrorCode),
}

fn handle_realtime_event(
    app: &AppHandle,
    settings: &nyvox_core::settings::VoiceInputSettings,
    event: RealtimeTranscriptEvent,
    committed_item: &mut Option<String>,
    partials: &mut PartialTranscriptCoalescer,
    recognition_gen: &Arc<AtomicU64>,
    gen: u64,
) -> RealtimeEventOutcome {
    match event {
        RealtimeTranscriptEvent::Ready { .. } => RealtimeEventOutcome::Continue,
        RealtimeTranscriptEvent::Committed { item_id } => {
            *committed_item = Some(item_id);
            RealtimeEventOutcome::Continue
        }
        RealtimeTranscriptEvent::Delta { item_id, text, .. } => {
            if settings.partial_transcripts && (item_id.is_none() || item_id == *committed_item) {
                partials.push(app, text);
            }
            RealtimeEventOutcome::Continue
        }
        RealtimeTranscriptEvent::Completed {
            item_id,
            transcript,
        } => {
            partials.flush(app);
            if item_id.is_some() && item_id != *committed_item {
                RealtimeEventOutcome::Failed(StableErrorCode::RealtimeProtocolError)
            } else if recognition_gen.load(Ordering::SeqCst) == gen {
                handle_final_text(app, settings, &transcript, recognition_gen, gen);
                RealtimeEventOutcome::Finished
            } else {
                // Session superseded/cancelled; stop without a terminal write.
                RealtimeEventOutcome::Failed(StableErrorCode::RealtimeProtocolError)
            }
        }
        RealtimeTranscriptEvent::Closed => {
            RealtimeEventOutcome::Failed(StableErrorCode::RealtimeProtocolError)
        }
    }
}

struct PartialTranscriptCoalescer {
    cadence: Duration,
    last_emit: Option<Instant>,
    pending: Option<String>,
}

impl PartialTranscriptCoalescer {
    fn new(cadence: Duration) -> Self {
        Self {
            cadence,
            last_emit: None,
            pending: None,
        }
    }

    fn push(&mut self, app: &AppHandle, text: String) {
        let now = Instant::now();
        let ready = self
            .last_emit
            .map(|last| now.duration_since(last) >= self.cadence)
            .unwrap_or(true);
        if ready {
            self.last_emit = Some(now);
            self.pending = None;
            emit_partial(app, text);
        } else {
            self.pending = Some(text);
        }
    }

    fn flush(&mut self, app: &AppHandle) {
        if let Some(text) = self.pending.take() {
            self.last_emit = Some(Instant::now());
            emit_partial(app, text);
        }
    }
}

fn handle_final_text(
    app: &AppHandle,
    settings: &nyvox_core::settings::VoiceInputSettings,
    text: &str,
    recognition_gen: &Arc<AtomicU64>,
    gen: u64,
) {
    let processed = BasicTextPostProcessor::default().process_final(
        text,
        TextProfile {
            language: settings.language,
            ..TextProfile::default()
        },
    );
    if processed.is_empty {
        emit(app, "state-transition", "empty", None, None, None);
        return;
    }
    if recognition_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    let main_focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    let hud_focused = app
        .get_webview_window("hud")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    let target = if main_focused || hud_focused {
        FocusTarget::NyvoxWindow
    } else {
        FocusTarget::ExternalApplication
    };
    let mode = output_mode_for_focus(settings.output_mode, target);
    let adapter = platform::PlatformInsertionAdapter;
    let insert_res = adapter.insert_text(InsertionRequest {
        text: processed.text.clone(),
        output_mode: mode,
    });
    if recognition_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    match insert_res.status {
        InsertionStatus::Inserted => emit(
            app,
            "final-transcript",
            "success",
            Some(processed.text),
            None,
            Some("已插入".to_owned()),
        ),
        InsertionStatus::CopiedToClipboard => emit(
            app,
            "final-transcript",
            "success",
            Some(processed.text),
            None,
            Some("已複製到剪貼簿".to_owned()),
        ),
        InsertionStatus::SkippedEmpty => emit(app, "state-transition", "empty", None, None, None),
        InsertionStatus::Failed(StableErrorCode::SecureInputBlocked) => {
            emit_failure(app, StableErrorCode::SecureInputBlocked, &processed.text);
        }
        InsertionStatus::Failed(other_code) => emit_failure(app, other_code, &processed.text),
    }
}

pub(crate) fn emit(
    app: &AppHandle,
    kind: &str,
    hud_state: &str,
    text: Option<String>,
    error_code: Option<String>,
    message: Option<String>,
) {
    dispatch_session_event(
        app,
        SessionEventPayload {
            sequence: 0,
            kind: kind.to_owned(),
            hud_state: hud_state.to_owned(),
            text,
            normalized_level: None,
            error_code,
            message,
            endpoint_host: None,
            dropped_audio_level_events: 0,
        },
    );
}

fn emit_partial(app: &AppHandle, text: String) {
    emit(
        app,
        "partial-transcript",
        "recognizing",
        Some(text),
        None,
        None,
    );
}

pub(crate) fn emit_failure(app: &AppHandle, code: StableErrorCode, preserved: &str) {
    let text = if preserved.is_empty() {
        None
    } else {
        Some(preserved.to_owned())
    };
    emit(
        app,
        "diagnostics",
        "failed-with-text",
        text,
        Some(format!("{code:?}")),
        Some(connection_message(code).to_owned()),
    );
}

/// Spawn the capture worker thread and return a sender for control commands.
pub fn start_capture_worker(app: &AppHandle) -> Sender<CaptureCommand> {
    let (tx, rx) = std::sync::mpsc::channel::<CaptureCommand>();
    let (frame_tx, frame_rx) =
        std::sync::mpsc::sync_channel::<CaptureFrame>(CAPTURE_FRAME_QUEUE_CAPACITY);
    let ingress_diagnostics = Arc::new(CaptureIngressDiagnostics::default());
    let app = app.clone();
    let control_tx = tx.clone();
    std::thread::spawn(move || {
        run_worker(app, rx, frame_rx, control_tx, frame_tx, ingress_diagnostics)
    });
    tx
}

fn run_worker(
    app: AppHandle,
    rx: Receiver<CaptureCommand>,
    frame_rx: Receiver<CaptureFrame>,
    control_tx: Sender<CaptureCommand>,
    frame_tx: SyncSender<CaptureFrame>,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
) {
    let mut worker = Worker::new(app, control_tx, frame_tx, ingress_diagnostics);
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(cmd) => worker.on_command(cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        loop {
            match frame_rx.try_recv() {
                Ok(frame) => worker.on_frame(&frame.samples, frame.format, frame.enqueue_elapsed),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}

struct Worker {
    app: AppHandle,
    control_tx: Sender<CaptureCommand>,
    frame_tx: SyncSender<CaptureFrame>,
    session: CoreVoiceCaptureSession,
    buffer: BoundedAudioBuffer,
    vad: EnergyVoiceActivityDetector,
    stream: Option<cpal::Stream>,
    mode: ActivationMode,
    recording: bool,
    tail_finalizing: bool,
    endpoint_host: String,
    last_level: Instant,
    seq: u64,
    next_session_id: u64,
    next_segment_id: u64,
    /// Bumped on new session / cancel to invalidate any in-flight recognition.
    recognition_gen: Arc<AtomicU64>,
    realtime_tx: Option<SyncSender<RealtimeCaptureCommand>>,
    realtime_degraded: Option<StableErrorCode>,
    /// True once finalization has been handed off to the realtime worker and we
    /// are awaiting its final transcript. If the realtime worker then reports a
    /// recoverable failure, the batch fallback runs against the still-buffered
    /// audio instead of failing the session.
    awaiting_realtime_final: bool,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
    callback_enqueue_samples: VecDeque<Duration>,
    callback_enqueue_p95: Option<Duration>,
    dropped_capture_frames: u64,
}

impl Worker {
    fn new(
        app: AppHandle,
        control_tx: Sender<CaptureCommand>,
        frame_tx: SyncSender<CaptureFrame>,
        ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
    ) -> Self {
        Self {
            app,
            control_tx,
            frame_tx,
            session: CoreVoiceCaptureSession::new(SessionId(0)),
            buffer: BoundedAudioBuffer::default(),
            vad: EnergyVoiceActivityDetector::default(),
            stream: None,
            mode: ActivationMode::PushToTalk,
            recording: false,
            tail_finalizing: false,
            endpoint_host: String::new(),
            last_level: Instant::now(),
            seq: 0,
            next_session_id: 1,
            next_segment_id: 1,
            recognition_gen: Arc::new(AtomicU64::new(0)),
            realtime_tx: None,
            realtime_degraded: None,
            awaiting_realtime_final: false,
            ingress_diagnostics,
            callback_enqueue_samples: VecDeque::with_capacity(128),
            callback_enqueue_p95: None,
            dropped_capture_frames: 0,
        }
    }

    fn on_command(&mut self, cmd: CaptureCommand) {
        match cmd {
            CaptureCommand::Pressed => self.on_pressed(),
            CaptureCommand::Released => self.on_released(),
            CaptureCommand::Cancel => self.on_cancel(),
            CaptureCommand::TailElapsed { session_id } => self.on_tail_elapsed(session_id),
            CaptureCommand::RealtimeFailed { code } => self.on_realtime_failed(code),
        }
    }

    fn on_pressed(&mut self) {
        if self.recording {
            if self.mode == ActivationMode::Toggle && !self.tail_finalizing {
                self.begin_final_tail();
            }
            return;
        }
        self.begin_recording();
    }

    fn on_released(&mut self) {
        if self.recording && self.mode == ActivationMode::PushToTalk && !self.tail_finalizing {
            self.begin_final_tail();
        }
    }

    fn on_cancel(&mut self) {
        // Invalidate any in-flight recognition so its result is discarded.
        self.recognition_gen.fetch_add(1, Ordering::SeqCst);
        self.awaiting_realtime_final = false;
        if !self.recording {
            return;
        }
        self.recording = false;
        self.tail_finalizing = false;
        self.stream = None;
        let _ = self.send_realtime_control(RealtimeCaptureCommand::Cancel);
        let _ = self.session.cancel();
        self.dispatch(self.payload("state-transition", "cancelled"));
    }

    /// The realtime worker hit a recoverable transport failure and deferred to
    /// us. Mark the session degraded and recover via the batch path. Mid-recording
    /// we just keep buffering and `finish_recording` takes the batch branch; if we
    /// had already handed off finalization we run the batch fallback now against
    /// the still-buffered audio. A superseded/cancelled session (not recording and
    /// not awaiting a final) is ignored.
    fn on_realtime_failed(&mut self, code: StableErrorCode) {
        self.realtime_tx = None;
        if self.realtime_degraded.is_none() {
            self.realtime_degraded = Some(code);
        }
        if self.awaiting_realtime_final {
            self.awaiting_realtime_final = false;
            let segment = self.current_segment();
            self.run_batch_fallback(segment);
        }
    }

    fn on_frame(
        &mut self,
        samples: &[i16],
        format: CapturedAudioFormat,
        enqueue_elapsed: Duration,
    ) {
        if !self.recording {
            return;
        }
        if self.callback_enqueue_samples.len() == 128 {
            self.callback_enqueue_samples.pop_front();
        }
        self.callback_enqueue_samples.push_back(enqueue_elapsed);
        self.callback_enqueue_p95 = duration_percentile(&self.callback_enqueue_samples, 0.95);
        self.dropped_capture_frames = self
            .ingress_diagnostics
            .dropped_frames
            .load(Ordering::Relaxed);
        let canonical = match normalize_to_canonical_audio(SegmentId(0), samples, format) {
            Ok(segment) => segment,
            Err(_) => return,
        };
        if let Some(tx) = self.realtime_tx.clone() {
            let command = RealtimeCaptureCommand::Frame {
                samples: samples.to_vec(),
                format,
                capture_time: self.buffer.total_recorded_duration(),
            };
            if let Err(error) = tx.try_send(command) {
                self.handle_realtime_send_error(error);
            }
        }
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
            if !self.tail_finalizing {
                self.begin_final_tail();
            }
        }
    }

    fn begin_recording(&mut self) {
        // A new session invalidates any recognition still running from a prior one.
        self.recognition_gen.fetch_add(1, Ordering::SeqCst);
        let settings = load_settings(&self.app);
        self.mode = settings.activation_mode;
        self.endpoint_host = sanitize_endpoint_host(&settings.endpoint_base_url);
        self.session = CoreVoiceCaptureSession::new(SessionId(self.next_session_id));
        self.next_session_id += 1;
        self.session.set_activation_mode(self.mode);
        self.buffer = BoundedAudioBuffer::new(to_capture_limits(&settings.capture_limits));
        self.realtime_degraded = None;
        self.awaiting_realtime_final = false;
        self.callback_enqueue_samples.clear();
        self.callback_enqueue_p95 = None;
        self.dropped_capture_frames = 0;
        self.ingress_diagnostics
            .dropped_frames
            .store(0, Ordering::Relaxed);
        let gen = self.recognition_gen.load(Ordering::SeqCst);
        // Pick the path from the persisted capability scan: realtime when the
        // endpoint is verified realtime (or never scanned / stale → attempt it and
        // rely on the WS→batch fallback). For known batch+sse / batch-only, skip
        // the realtime worker entirely and recognize over the batch path directly.
        let capability = settings.fresh_capability();
        let use_realtime = matches!(
            capability,
            DetectedCapability::Realtime | DetectedCapability::Unknown
        );
        self.realtime_tx = if use_realtime {
            let warm_session = current_credential(&self.app).and_then(|credential| {
                take_warmed_realtime_session(&self.app, &settings, &credential)
            });
            Some(spawn_realtime_recognition(
                self.app.clone(),
                self.control_tx.clone(),
                gen,
                Arc::clone(&self.recognition_gen),
                warm_session,
            ))
        } else {
            None
        };

        match open_input_stream(self.frame_tx.clone(), Arc::clone(&self.ingress_diagnostics)) {
            Ok(stream) => {
                self.stream = Some(stream);
                let _ = VoiceCaptureSession::start(&mut self.session);
                self.recording = true;
                self.tail_finalizing = false;
                self.last_level = Instant::now();
                let mut payload = self.payload("state-transition", "recording");
                payload.endpoint_host = Some(self.endpoint_host.clone());
                self.dispatch(payload);
            }
            Err(code) => {
                let _ = self.send_realtime_control(RealtimeCaptureCommand::Cancel);
                self.dispatch_failure(code);
            }
        }
    }

    fn begin_final_tail(&mut self) {
        if !self.recording || self.tail_finalizing {
            return;
        }
        self.tail_finalizing = true;
        let _ = self.session.begin_final_tail();
        self.dispatch(self.payload("state-transition", "tail-finalizing"));
        let tx = self.control_tx.clone();
        let session_id = self.current_session_id();
        std::thread::spawn(move || {
            std::thread::sleep(DEFAULT_FINAL_CAPTURE_TAIL);
            let _ = tx.send(CaptureCommand::TailElapsed { session_id });
        });
    }

    fn current_session_id(&self) -> u64 {
        self.next_session_id.saturating_sub(1)
    }

    fn on_tail_elapsed(&mut self, session_id: u64) {
        if session_id != self.current_session_id() || !self.tail_finalizing {
            return;
        }
        self.finish_recording();
    }

    fn finish_recording(&mut self) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.tail_finalizing = false;
        self.stream = None;

        let segment = self.current_segment();

        let activity = self.vad.detect(&segment);
        if activity.is_speech {
            let _ = self.session.finish_final_tail();
            self.dispatch(self.payload("state-transition", "recognizing"));
            if self.realtime_tx.is_some()
                && self.realtime_degraded.is_none()
                && self.send_realtime_control(RealtimeCaptureCommand::Commit)
            {
                // The realtime worker owns final handling from here. Watch for a
                // recoverable failure so we can fall back to the buffered audio.
                self.awaiting_realtime_final = true;
            } else {
                self.run_batch_fallback(segment);
            }
        } else {
            let _ = self.send_realtime_control(RealtimeCaptureCommand::Cancel);
            let _ = self.session.complete_silence_only();
            self.dispatch(self.payload("state-transition", terminal_hud_state(false)));
        }
    }

    /// Snapshot the full buffered recording as an `AudioSegment`.
    fn current_segment(&mut self) -> AudioSegment {
        let total = self.buffer.total_recorded_duration();
        let segment =
            self.buffer
                .segment_with_context(SegmentId(self.next_segment_id), Duration::ZERO, total);
        self.next_segment_id += 1;
        segment
    }

    /// Recognize the buffered audio over the batch path. Used both when the
    /// realtime path was already degraded at finalize and when a recoverable
    /// realtime failure surfaces after finalization was handed off. The HUD stays
    /// in `recognizing`; the recovery card is reserved for a batch failure.
    fn run_batch_fallback(&mut self, segment: AudioSegment) {
        if let Some(code) = self.realtime_degraded {
            self.dispatch_downgraded(code);
        }
        let gen = self.recognition_gen.load(Ordering::SeqCst);
        spawn_recognition(
            self.app.clone(),
            segment,
            gen,
            Arc::clone(&self.recognition_gen),
        );
    }

    fn send_realtime_control(&mut self, command: RealtimeCaptureCommand) -> bool {
        if let Some(tx) = self.realtime_tx.take() {
            if let Err(error) = tx.try_send(command) {
                self.handle_realtime_send_error(error);
                return false;
            }
            return true;
        }
        false
    }

    fn handle_realtime_send_error(&mut self, error: TrySendError<RealtimeCaptureCommand>) {
        self.realtime_degraded = Some(match error {
            TrySendError::Full(_) => StableErrorCode::RealtimeBackpressure,
            TrySendError::Disconnected(_) => StableErrorCode::RealtimeUnavailable,
        });
        self.realtime_tx = None;
    }

    fn dispatch_failure(&mut self, code: StableErrorCode) {
        let mut payload = self.payload("diagnostics", "failed-with-text");
        payload.error_code = Some(format!("{code:?}"));
        payload.message = Some(connection_message(code).to_owned());
        self.dispatch(payload);
    }

    /// Recoverable degradation is presented quietly: stay in `recognizing` with
    /// at most a faint hint. The stable code is retained for diagnostics only.
    fn dispatch_downgraded(&mut self, code: StableErrorCode) {
        let mut payload = self.payload("diagnostics", "recognizing");
        payload.error_code = Some(format!("{code:?}"));
        payload.message = Some("重新辨識中…".to_owned());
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
            message: None,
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
fn open_input_stream(
    tx: SyncSender<CaptureFrame>,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
) -> Result<cpal::Stream, StableErrorCode> {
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
        SampleFormat::I16 => build_stream::<i16>(&device, &config, format, tx, ingress_diagnostics),
        SampleFormat::I32 => build_stream::<i32>(&device, &config, format, tx, ingress_diagnostics),
        SampleFormat::I8 => build_stream::<i8>(&device, &config, format, tx, ingress_diagnostics),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, format, tx, ingress_diagnostics),
        SampleFormat::F32 => build_stream::<f32>(&device, &config, format, tx, ingress_diagnostics),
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
    tx: SyncSender<CaptureFrame>,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    i16: FromSample<T>,
{
    device.build_input_stream::<T, _, _>(
        config,
        move |data: &[T], _| {
            let started = Instant::now();
            let samples: Vec<i16> = data.iter().map(|&s| i16::from_sample(s)).collect();
            let frame = CaptureFrame {
                samples,
                format,
                enqueue_elapsed: started.elapsed(),
            };
            if let Err(TrySendError::Full(_)) = tx.try_send(frame) {
                ingress_diagnostics
                    .dropped_frames
                    .fetch_add(1, Ordering::Relaxed);
            }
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
    fn recoverable_realtime_failures_defer_to_batch() {
        // Transport-layer faults: the batch path can still recognize the buffered
        // audio, so the realtime worker defers instead of failing the session.
        for code in [
            StableErrorCode::RealtimeProtocolError,
            StableErrorCode::RealtimeUnavailable,
            StableErrorCode::RealtimeBackpressure,
            StableErrorCode::RecognitionTimeout,
            StableErrorCode::NetworkUnreachable,
        ] {
            assert!(
                realtime_failure_is_recoverable(code),
                "{code:?} should be recoverable"
            );
            assert_eq!(
                decide_realtime_failure(code, 7, 7),
                RealtimeFailureAction::Defer(code),
                "{code:?} should defer to batch"
            );
        }
    }

    #[test]
    fn non_recoverable_realtime_failures_fail_directly() {
        // Shared preconditions / provider verdicts: a batch retry would fail the
        // same way, so surface the accurate error directly without a batch attempt.
        for code in [
            StableErrorCode::ConfigurationMissing,
            StableErrorCode::CredentialMissing,
            StableErrorCode::CredentialStorageUnavailable,
            StableErrorCode::ProviderAuthFailed,
            StableErrorCode::ProviderQuotaExhausted,
            StableErrorCode::ProviderRateLimited,
            StableErrorCode::ProviderIncompatible,
        ] {
            assert!(
                !realtime_failure_is_recoverable(code),
                "{code:?} should not be recoverable"
            );
            assert_eq!(
                decide_realtime_failure(code, 7, 7),
                RealtimeFailureAction::Fail(code),
                "{code:?} should fail directly"
            );
        }
    }

    #[test]
    fn superseded_session_drops_realtime_failure() {
        // A recoverable code on a stale generation must neither emit a terminal
        // failure nor trigger a second (batch) terminal outcome.
        assert_eq!(
            decide_realtime_failure(StableErrorCode::RealtimeProtocolError, 3, 4),
            RealtimeFailureAction::Drop,
        );
    }

    #[test]
    fn duration_percentile_reports_upper_tail() {
        let samples = VecDeque::from([
            Duration::from_micros(10),
            Duration::from_micros(20),
            Duration::from_micros(30),
            Duration::from_micros(40),
        ]);
        assert_eq!(
            duration_percentile(&samples, 0.95),
            Some(Duration::from_micros(40))
        );
    }

    #[test]
    fn realtime_queue_capacity_is_bounded_for_cold_start() {
        assert!(REALTIME_QUEUE_CAPACITY > 0);
        assert!(REALTIME_QUEUE_CAPACITY <= 128);
    }

    #[test]
    fn capture_frame_queue_capacity_is_bounded() {
        assert!(CAPTURE_FRAME_QUEUE_CAPACITY > 0);
        assert!(CAPTURE_FRAME_QUEUE_CAPACITY <= 256);
    }

    #[test]
    fn partial_cadence_is_bounded_for_hud_smoothness() {
        assert!(PARTIAL_CADENCE >= Duration::from_millis(80));
        assert!(PARTIAL_CADENCE <= Duration::from_millis(120));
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
