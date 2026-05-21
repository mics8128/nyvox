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
    normalize_to_canonical_audio, BoundedAudioBuffer, CaptureAudioCleaner, CapturedAudioFormat,
    GateState, StreamingLinearResampler,
};
use nyvox_core::diagnostics::sanitize_endpoint_host;
use nyvox_core::engine::{
    RealtimeAudioFrame, RealtimeRecognitionEngine, RealtimeRecognitionOptions,
    RealtimeTranscriptEvent, RealtimeTranscriptionSession, SpeechRecognitionEngine,
};
use nyvox_core::insertion::{
    output_mode_for_focus, FocusTarget, InsertionRequest, InsertionStatus, TextInsertionAdapter,
};
use nyvox_core::post_processing::{BasicTextPostProcessor, TextPostProcessor, TextProfile};
use nyvox_core::session::{
    CaptureLimits, CoreVoiceCaptureSession, VoiceCaptureSession, DEFAULT_FINAL_CAPTURE_TAIL,
};
use nyvox_core::settings::{ActivationMode, CaptureLimitSettings, EndpointProfile, RealtimeShape};
use nyvox_core::types::{
    AudioSegment, RecognitionOptions, SegmentId, SessionId, StableErrorCode, TranscriptResult,
};
use nyvox_core::vad::{rms_dbfs, VoicedDurationGate};
use nyvox_engine_openai::OpenAiCompatibleEngine;
use tauri::{AppHandle, Manager};

use crate::{
    build_engine_config, connection_message, current_credential, dispatch_session_event,
    load_settings, platform, take_warmed_realtime_session, ActiveContextDiagnostics,
    SessionEventPayload,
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
/// A noticeable pause between realtime turn segments becomes a lightweight word
/// boundary. Shorter pauses keep the existing character-aware join behavior.
const PAUSE_SPACE_THRESHOLD: Duration = Duration::from_millis(1_000);
/// Overall budget for the realtime commit→final transcript wait. If no terminal
/// transcript arrives within this window, finalize falls back to the batch path
/// instead of blocking on the per-read socket timeout (which is the long HTTP
/// timeout). Polled at [`REALTIME_FINAL_POLL`] so the deadline is enforced.
const REALTIME_FINAL_DEADLINE: Duration = Duration::from_secs(5);
const REALTIME_FINAL_POLL: Duration = Duration::from_millis(200);
/// Realtime stream sample rate (the resampler converts every device frame to it).
const REALTIME_SAMPLE_RATE_HZ: u32 = 24_000;
/// Pre-roll lead-in retained while the realtime gate is closed so a speech onset
/// after skipped non-speech is not clipped. ~200 ms, matching the capture pre-roll.
const REALTIME_PRE_ROLL: Duration = Duration::from_millis(200);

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
        display_gen: u64,
        code: StableErrorCode,
        preserved_text: String,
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

/// Bounded ring of the most recent cleaned realtime samples kept while the gate is
/// closed. When the gate reopens after suppressed non-speech, the buffered
/// lead-in is prepended to the first speech frame so the onset is not clipped.
struct RealtimePreRoll {
    capacity_samples: usize,
    samples: VecDeque<i16>,
}

impl RealtimePreRoll {
    fn new(sample_rate_hz: u32, duration: Duration) -> Self {
        let capacity_samples = (duration.as_secs_f64() * sample_rate_hz as f64).round() as usize;
        Self {
            capacity_samples,
            samples: VecDeque::with_capacity(capacity_samples),
        }
    }

    /// Retain a closed-gate frame as pre-roll, dropping the oldest samples beyond
    /// the configured lead-in window.
    fn push(&mut self, frame: &[i16]) {
        if self.capacity_samples == 0 {
            return;
        }
        self.samples.extend(frame.iter().copied());
        while self.samples.len() > self.capacity_samples {
            self.samples.pop_front();
        }
    }

    /// Drain the buffered lead-in (oldest first) and prepend it to `frame`, then
    /// clear the ring so each onset prepends the lead-in at most once.
    fn take_lead_in(&mut self, frame: Vec<i16>) -> Vec<i16> {
        if self.samples.is_empty() {
            return frame;
        }
        let mut out = Vec::with_capacity(self.samples.len() + frame.len());
        out.extend(self.samples.drain(..));
        out.extend(frame);
        out
    }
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

/// Whether the batch-path recognition should attempt SSE streaming. SSE live
/// preview is used only when recognizing over the primary model (not a
/// fallback-model recovery) and the profile either proves SSE or is unknown
/// (attempt + rely on the runtime downgrade). A profile that proves the primary
/// has no SSE (e.g. whisper-1) recognizes over plain batch.
fn recognition_path_streams(profile: &EndpointProfile, primary_has_batch: bool) -> bool {
    if !primary_has_batch {
        // Fallback-model recovery: one clean batch final, no SSE stitching.
        return false;
    }
    !profile.is_known() || profile.sse_supported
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
    /// Session cancelled (`cancel_gen` moved on): drop silently so a cancelled
    /// recognition never reaches the HUD and no second terminal outcome runs.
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

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RecognitionGenerationState {
    owns_hud: bool,
    can_deliver_final: bool,
}

#[cfg(test)]
fn recognition_generation_state(
    display_gen: u64,
    current_display_gen: u64,
    cancel_generation: u64,
    current_cancel_generation: u64,
) -> RecognitionGenerationState {
    RecognitionGenerationState {
        owns_hud: display_gen == current_display_gen,
        can_deliver_final: cancel_generation == current_cancel_generation,
    }
}

/// Terminal-or-defer decision for a realtime worker failure. A recoverable
/// failure is handed back to the capture [`Worker`] (which recognizes the
/// buffered audio over the batch path) *without* writing a terminal HUD state; a
/// non-recoverable failure surfaces the recovery card directly. Either way, a
/// session that has been cancelled (`cancel_gen` moved on) is dropped silently
/// so a cancelled failure never reaches the HUD.
fn fail_or_defer(
    app: &AppHandle,
    control_tx: &Sender<CaptureCommand>,
    display_gen: u64,
    code: StableErrorCode,
    cancel_gen: &Arc<AtomicU64>,
    cancel_generation: u64,
) {
    fail_or_defer_with_text(
        app,
        control_tx,
        display_gen,
        code,
        "",
        cancel_gen,
        cancel_generation,
    );
}

fn fail_or_defer_with_text(
    app: &AppHandle,
    control_tx: &Sender<CaptureCommand>,
    display_gen: u64,
    code: StableErrorCode,
    preserved_text: &str,
    cancel_gen: &Arc<AtomicU64>,
    cancel_generation: u64,
) {
    match decide_realtime_failure(code, cancel_generation, cancel_gen.load(Ordering::SeqCst)) {
        RealtimeFailureAction::Drop => {}
        RealtimeFailureAction::Defer(code) => {
            let _ = control_tx.send(CaptureCommand::RealtimeFailed {
                display_gen,
                code,
                preserved_text: preserved_text.to_owned(),
            });
        }
        RealtimeFailureAction::Fail(code) => emit_failure(app, code, preserved_text),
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

/// Transcribe a completed capture off the worker thread. `display_gen` decides
/// whether this recognition still owns HUD/live-preview updates; `cancel_gen`
/// decides whether the recognition is still allowed to deliver final text.
/// Decide how the title context prompt is delivered for a session, given the
/// snapshot, the sharing setting, and the resolved path/shape. Batch and SSE
/// always carry prompts; realtime carries one only on the `server-vad` shape.
fn compute_context_delivery(
    context: &nyvox_core::context::ActiveApplicationContext,
    sharing_enabled: bool,
    title_prompt: Option<&str>,
    use_realtime: bool,
    realtime_shape: RealtimeShape,
) -> nyvox_core::context::PromptContextDelivery {
    use nyvox_core::context::{PromptContextDelivery, PromptOmissionReason};

    let path_supports_prompt = if use_realtime {
        matches!(realtime_shape, RealtimeShape::ServerVad | RealtimeShape::None)
    } else {
        true
    };

    if !sharing_enabled {
        return PromptContextDelivery::omitted(
            path_supports_prompt,
            PromptOmissionReason::SharingDisabled,
        );
    }
    if context.target_is_nyvox {
        return PromptContextDelivery::omitted(
            path_supports_prompt,
            PromptOmissionReason::TargetIsNyvox,
        );
    }
    let Some(title) = title_prompt else {
        return PromptContextDelivery::omitted(path_supports_prompt, PromptOmissionReason::NoTitle);
    };
    if !path_supports_prompt {
        return PromptContextDelivery::omitted(
            false,
            PromptOmissionReason::RealtimeContinuousUnsupported,
        );
    }
    PromptContextDelivery::sent(title)
}

#[allow(clippy::too_many_arguments)]
fn spawn_recognition(
    app: AppHandle,
    segment: AudioSegment,
    display_gen: u64,
    recognition_gen: Arc<AtomicU64>,
    cancel_generation: u64,
    cancel_gen: Arc<AtomicU64>,
    preserved_text: String,
    context_title_prompt: Option<String>,
) {
    std::thread::spawn(move || {
        run_recognition(
            app,
            segment,
            display_gen,
            recognition_gen,
            cancel_generation,
            cancel_gen,
            preserved_text,
            context_title_prompt,
        )
    });
}

#[allow(clippy::too_many_arguments)]
fn run_recognition(
    app: AppHandle,
    segment: AudioSegment,
    display_gen: u64,
    recognition_gen: Arc<AtomicU64>,
    cancel_generation: u64,
    cancel_gen: Arc<AtomicU64>,
    preserved_text: String,
    // Title-only context fragment snapshotted at recording start (already gated by
    // the active-title sharing setting). Batch/SSE always carry prompts.
    context_title_prompt: Option<String>,
) {
    let owns_hud = |rg: &Arc<AtomicU64>| rg.load(Ordering::SeqCst) == display_gen;
    let not_cancelled = |cg: &Arc<AtomicU64>| cg.load(Ordering::SeqCst) == cancel_generation;

    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        if owns_hud(&recognition_gen) && not_cancelled(&cancel_gen) {
            emit_failure(&app, StableErrorCode::ConfigurationMissing, &preserved_text);
        }
        return;
    }
    let Some(credential) = current_credential(&app) else {
        if owns_hud(&recognition_gen) && not_cancelled(&cancel_gen) {
            emit_failure(&app, StableErrorCode::CredentialMissing, &preserved_text);
        }
        return;
    };

    let engine = match OpenAiCompatibleEngine::new(build_engine_config(&settings, &credential)) {
        Ok(engine) => engine,
        Err(code) => {
            if owns_hud(&recognition_gen) && not_cancelled(&cancel_gen) {
                emit_failure(&app, code, &preserved_text);
            }
            return;
        }
    };

    // Pick the batch-path model. When the primary model has no batch path
    // (realtime-only profile) we recognize over the configured batch-fallback
    // model; when neither is available there is nothing to fall back to and we
    // report a text-preserving terminal failure rather than 404 silently.
    let profile = settings.fresh_profile();
    let primary_has_batch = !profile.is_known() || profile.batch_supported;
    let batch_model = if primary_has_batch {
        None
    } else if !settings.fallback_model.trim().is_empty() {
        Some(settings.fallback_model.trim().to_owned())
    } else {
        if owns_hud(&recognition_gen) && not_cancelled(&cancel_gen) {
            emit_failure(&app, StableErrorCode::RealtimeUnavailable, &preserved_text);
        }
        return;
    };

    let options = RecognitionOptions {
        language_preference: settings.language,
        model: batch_model,
        prompt: prompt_option(&settings),
        context_title_prompt,
        partial_transcripts: settings.partial_transcripts,
    };

    let mut last_partial = preserved_text;
    // SSE live preview is only used when the (batch-path) model proves SSE; an
    // unknown/stale profile attempts streaming and relies on the runtime
    // downgrade. whisper-1 / realtime-only fallbacks recognize over plain batch.
    let should_stream = recognition_path_streams(&profile, primary_has_batch);
    let result = if should_stream {
        let app_cb = app.clone();
        let rg_cb = recognition_gen.clone();
        let cg_cb = cancel_gen.clone();
        let last = &mut last_partial;
        let streamed = engine.transcribe_stream_required(
            &segment,
            &options,
            &mut move |tr: TranscriptResult| {
                if rg_cb.load(Ordering::SeqCst) == display_gen
                    && cg_cb.load(Ordering::SeqCst) == cancel_generation
                {
                    *last = tr.text.clone();
                    emit_partial(&app_cb, tr.text);
                }
            },
        );
        // If the SSE stream fails despite a reachable provider, recover over the
        // plain batch path (a single clean result) instead of surfacing a hard
        // StreamingFailed — the user keeps the transcription.
        match streamed {
            Err(StableErrorCode::StreamingFailed) => engine.transcribe_batch(&segment, &options),
            other => other,
        }
    } else {
        engine.transcribe_batch(&segment, &options)
    };

    if !not_cancelled(&cancel_gen) {
        return;
    }

    match result {
        Ok(transcript) => {
            handle_final_text(
                &app,
                &settings,
                &transcript.text,
                &recognition_gen,
                display_gen,
            );
        }
        Err(code) => {
            if owns_hud(&recognition_gen) {
                emit_failure(&app, code, &last_partial);
            }
        }
    }
    if settings.developer_mode {
        eprintln!("[recognition] diagnostics: {:?}", engine.diagnostics());
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_realtime_recognition(
    app: AppHandle,
    control_tx: Sender<CaptureCommand>,
    display_gen: u64,
    recognition_gen: Arc<AtomicU64>,
    cancel_generation: u64,
    cancel_gen: Arc<AtomicU64>,
    warm_session: Option<Box<dyn RealtimeTranscriptionSession + Send>>,
    context_title_prompt: Option<String>,
) -> SyncSender<RealtimeCaptureCommand> {
    let (tx, rx) = std::sync::mpsc::sync_channel(REALTIME_QUEUE_CAPACITY);
    std::thread::spawn(move || {
        run_realtime_recognition(
            app,
            control_tx,
            rx,
            display_gen,
            recognition_gen,
            cancel_generation,
            cancel_gen,
            warm_session,
            context_title_prompt,
        )
    });
    tx
}

#[allow(clippy::too_many_arguments)]
fn run_realtime_recognition(
    app: AppHandle,
    control_tx: Sender<CaptureCommand>,
    rx: Receiver<RealtimeCaptureCommand>,
    display_gen: u64,
    recognition_gen: Arc<AtomicU64>,
    cancel_generation: u64,
    cancel_gen: Arc<AtomicU64>,
    warm_session: Option<Box<dyn RealtimeTranscriptionSession + Send>>,
    // Title-only context fragment (already gated by the sharing setting). The
    // engine sends it only on the server-vad shape; continuous/manual omit it.
    context_title_prompt: Option<String>,
) {
    let not_cancelled = |cg: &Arc<AtomicU64>| cg.load(Ordering::SeqCst) == cancel_generation;
    let settings = load_settings(&app);
    if settings.endpoint_base_url.trim().is_empty() || settings.model.trim().is_empty() {
        fail_or_defer(
            &app,
            &control_tx,
            display_gen,
            StableErrorCode::ConfigurationMissing,
            &cancel_gen,
            cancel_generation,
        );
        return;
    }
    let Some(credential) = current_credential(&app) else {
        fail_or_defer(
            &app,
            &control_tx,
            display_gen,
            StableErrorCode::CredentialMissing,
            &cancel_gen,
            cancel_generation,
        );
        return;
    };
    let config = build_engine_config(&settings, &credential);
    let recognition_options = RecognitionOptions {
        language_preference: settings.language,
        model: None,
        prompt: prompt_option(&settings),
        context_title_prompt,
        partial_transcripts: settings.partial_transcripts,
    };
    let realtime_model = match config.realtime_model(&recognition_options) {
        Ok(model) => model,
        Err(code) => {
            fail_or_defer(
                &app,
                &control_tx,
                display_gen,
                code,
                &cancel_gen,
                cancel_generation,
            );
            return;
        }
    };
    // Open the session with the profile's recorded shape, and carry the separate
    // batch-fallback model (not the primary) as the recovery model role.
    let realtime_options = RealtimeRecognitionOptions::from_recognition_options(
        &recognition_options,
        settings.fallback_model.clone(),
        realtime_model,
    )
    .with_realtime_shape(settings.fresh_profile().realtime_shape);
    let mut session = if let Some(session) = warm_session {
        session
    } else {
        let engine = match OpenAiCompatibleEngine::new(config) {
            Ok(engine) => engine,
            Err(code) => {
                fail_or_defer(
                    &app,
                    &control_tx,
                    display_gen,
                    code,
                    &cancel_gen,
                    cancel_generation,
                );
                return;
            }
        };
        match engine.open_realtime_session(&realtime_options) {
            Ok(session) => session,
            Err(code) => {
                fail_or_defer(
                    &app,
                    &control_tx,
                    display_gen,
                    code,
                    &cancel_gen,
                    cancel_generation,
                );
                return;
            }
        }
    };
    let mut resampler: Option<StreamingLinearResampler> = None;
    // Realtime cleanup runs on this thread (never the cpal callback). Its gate
    // drives whether sustained non-speech is skipped; the pre-roll ring keeps the
    // most recent ~200 ms so a speech onset after a skip is not clipped.
    let mut cleaner = CaptureAudioCleaner::new(REALTIME_SAMPLE_RATE_HZ);
    let mut pre_roll = RealtimePreRoll::new(REALTIME_SAMPLE_RATE_HZ, REALTIME_PRE_ROLL);
    let mut transcript_state = RealtimeTranscriptState::default();
    let mut partials = PartialTranscriptCoalescer::new(PARTIAL_CADENCE);

    while let Ok(command) = rx.recv() {
        if !not_cancelled(&cancel_gen) {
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
                let Ok(mut pcm_i16) = resampler.process(&samples) else {
                    continue;
                };
                if pcm_i16.is_empty() {
                    continue;
                }
                let format = resampler.target_format();
                let gate = cleaner.process_frame(&mut pcm_i16);
                // Suppress sustained non-speech: once the gate is closed past the
                // hangover, stop appending and just retain the frame as pre-roll.
                // On reopen, prepend the buffered pre-roll so the onset is intact.
                // Brief intra-speech pauses keep the gate open (hangover) and stream.
                let to_append = match gate {
                    GateState::Closed => {
                        pre_roll.push(&pcm_i16);
                        None
                    }
                    GateState::Open => Some(pre_roll.take_lead_in(pcm_i16)),
                };
                if let Some(pcm_i16) = to_append {
                    if let Err(code) = session.append_audio(RealtimeAudioFrame {
                        pcm_i16,
                        format,
                        capture_time,
                    }) {
                        let _ = session.close();
                        fail_or_defer_with_text(
                            &app,
                            &control_tx,
                            display_gen,
                            code,
                            &transcript_state.preserved_text(),
                            &cancel_gen,
                            cancel_generation,
                        );
                        return;
                    }
                }
                loop {
                    match session.poll_event(Duration::ZERO) {
                        Ok(Some(event)) => match handle_realtime_event(
                            &app,
                            &settings,
                            event,
                            &mut transcript_state,
                            &mut partials,
                            &recognition_gen,
                            display_gen,
                            &cancel_gen,
                            cancel_generation,
                        ) {
                            RealtimeEventOutcome::Continue => {}
                            RealtimeEventOutcome::Finished => {
                                let _ = session.close();
                                return;
                            }
                            RealtimeEventOutcome::Failed(code) => {
                                let _ = session.close();
                                fail_or_defer_with_text(
                                    &app,
                                    &control_tx,
                                    display_gen,
                                    code,
                                    &transcript_state.preserved_text(),
                                    &cancel_gen,
                                    cancel_generation,
                                );
                                return;
                            }
                        },
                        Ok(None) => break,
                        Err(code) => {
                            let _ = session.close();
                            fail_or_defer_with_text(
                                &app,
                                &control_tx,
                                display_gen,
                                code,
                                &transcript_state.preserved_text(),
                                &cancel_gen,
                                cancel_generation,
                            );
                            return;
                        }
                    }
                }
            }
            RealtimeCaptureCommand::Commit => {
                transcript_state.begin_finalizing();
                if let Err(code) = session.commit() {
                    let _ = session.close();
                    fail_or_defer_with_text(
                        &app,
                        &control_tx,
                        display_gen,
                        code,
                        &transcript_state.preserved_text(),
                        &cancel_gen,
                        cancel_generation,
                    );
                    return;
                }
                // Bounded commit→final wait: poll on a short interval and give up
                // after REALTIME_FINAL_DEADLINE, deferring to the batch path rather
                // than blocking on the long per-read socket timeout if the provider
                // never sends a terminal transcript.
                let final_deadline = Instant::now() + REALTIME_FINAL_DEADLINE;
                loop {
                    if Instant::now() >= final_deadline {
                        let _ = session.close();
                        fail_or_defer_with_text(
                            &app,
                            &control_tx,
                            display_gen,
                            StableErrorCode::RecognitionTimeout,
                            &transcript_state.preserved_text(),
                            &cancel_gen,
                            cancel_generation,
                        );
                        return;
                    }
                    match session.poll_event(REALTIME_FINAL_POLL) {
                        Ok(Some(event)) => match handle_realtime_event(
                            &app,
                            &settings,
                            event,
                            &mut transcript_state,
                            &mut partials,
                            &recognition_gen,
                            display_gen,
                            &cancel_gen,
                            cancel_generation,
                        ) {
                            RealtimeEventOutcome::Continue => {}
                            RealtimeEventOutcome::Finished => {
                                let _ = session.close();
                                return;
                            }
                            RealtimeEventOutcome::Failed(code) => {
                                let _ = session.close();
                                fail_or_defer_with_text(
                                    &app,
                                    &control_tx,
                                    display_gen,
                                    code,
                                    &transcript_state.preserved_text(),
                                    &cancel_gen,
                                    cancel_generation,
                                );
                                return;
                            }
                        },
                        // No event yet within the poll window — keep waiting until
                        // the overall deadline above fires.
                        Ok(None) => {}
                        Err(code) => {
                            let _ = session.close();
                            fail_or_defer_with_text(
                                &app,
                                &control_tx,
                                display_gen,
                                code,
                                &transcript_state.preserved_text(),
                                &cancel_gen,
                                cancel_generation,
                            );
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

#[derive(Debug, Default, PartialEq, Eq)]
struct RealtimeTranscriptState {
    current_item: Option<String>,
    final_commit_item: Option<String>,
    accumulated: String,
    current_segment: String,
    current_segment_started_at: Option<Instant>,
    last_completed_at: Option<Instant>,
    pause_join_diagnostics: PauseJoinDiagnostics,
    finalizing: bool,
    finalized: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PauseJoinDiagnostics {
    existing_join_count: u64,
    inserted_space_count: u64,
    last_pause: Option<Duration>,
    last_decision: Option<PauseJoinDecision>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PauseJoinDecision {
    ExistingJoin,
    InsertedSpace,
}

#[derive(Debug, PartialEq, Eq)]
enum RealtimeTranscriptUpdate {
    Continue,
    Preview(String),
    Final(String),
    Failed(StableErrorCode),
}

impl RealtimeTranscriptState {
    fn begin_finalizing(&mut self) {
        self.finalizing = true;
    }

    fn preserved_text(&self) -> String {
        self.preserved_text_at(Instant::now())
    }

    fn preserved_text_at(&self, now: Instant) -> String {
        let pause = self
            .last_completed_at
            .map(|completed_at| self.current_segment_started_at.unwrap_or(now) - completed_at);
        join_transcript_segments_with_pause(&self.accumulated, &self.current_segment, pause).0
    }

    fn apply(&mut self, event: RealtimeTranscriptEvent) -> RealtimeTranscriptUpdate {
        self.apply_at(event, Instant::now())
    }

    fn apply_at(
        &mut self,
        event: RealtimeTranscriptEvent,
        now: Instant,
    ) -> RealtimeTranscriptUpdate {
        match event {
            RealtimeTranscriptEvent::Ready { .. } => RealtimeTranscriptUpdate::Continue,
            RealtimeTranscriptEvent::Committed { item_id } => {
                self.establish_item(item_id.clone());
                if self.finalizing && self.final_commit_item.is_none() {
                    self.final_commit_item = Some(item_id);
                }
                RealtimeTranscriptUpdate::Continue
            }
            RealtimeTranscriptEvent::Delta { item_id, text, .. } => {
                if !self.accept_item(item_id) {
                    return RealtimeTranscriptUpdate::Continue;
                }
                if self.current_segment.is_empty() {
                    self.current_segment_started_at = Some(now);
                }
                self.current_segment.push_str(&text);
                RealtimeTranscriptUpdate::Preview(self.preserved_text_at(now))
            }
            RealtimeTranscriptEvent::Completed {
                item_id,
                transcript,
            } => {
                if !self.accept_item(item_id.clone()) {
                    return RealtimeTranscriptUpdate::Continue;
                }
                let completed = if transcript.trim().is_empty() {
                    self.current_segment.clone()
                } else {
                    transcript
                };
                let completed = completed.trim();
                if !completed.is_empty() {
                    let joins_existing_segment = !self.accumulated.trim().is_empty();
                    let pause = self.last_completed_at.map(|completed_at| {
                        self.current_segment_started_at.unwrap_or(now) - completed_at
                    });
                    let (joined, decision) =
                        join_transcript_segments_with_pause(&self.accumulated, completed, pause);
                    self.accumulated = joined;
                    if joins_existing_segment {
                        self.record_pause_join(pause, decision);
                    }
                    self.last_completed_at = Some(now);
                }
                self.current_segment.clear();
                self.current_segment_started_at = None;
                self.current_item = None;

                let matches_final_commit = match (&self.final_commit_item, item_id.as_deref()) {
                    (Some(expected), Some(actual)) => expected == actual,
                    // No commit item pinned yet: while finalizing, accept the first
                    // completed transcript as final. Covers providers that send the
                    // trailing Completed (with or without an item id) before — or
                    // instead of — the buffer-committed acknowledgement, which would
                    // otherwise leave the finalize loop waiting until timeout.
                    (None, _) => self.finalizing,
                    (Some(_), None) => false,
                };
                if self.finalizing && matches_final_commit {
                    self.finalized = true;
                    RealtimeTranscriptUpdate::Final(self.accumulated.clone())
                } else if self.accumulated.is_empty() {
                    RealtimeTranscriptUpdate::Continue
                } else {
                    RealtimeTranscriptUpdate::Preview(self.accumulated.clone())
                }
            }
            RealtimeTranscriptEvent::Closed => {
                RealtimeTranscriptUpdate::Failed(StableErrorCode::RealtimeProtocolError)
            }
        }
    }

    #[cfg(test)]
    fn pause_join_diagnostics(&self) -> PauseJoinDiagnostics {
        self.pause_join_diagnostics
    }

    fn record_pause_join(&mut self, pause: Option<Duration>, decision: PauseJoinDecision) {
        match decision {
            PauseJoinDecision::ExistingJoin => self.pause_join_diagnostics.existing_join_count += 1,
            PauseJoinDecision::InsertedSpace => {
                self.pause_join_diagnostics.inserted_space_count += 1
            }
        }
        self.pause_join_diagnostics.last_pause = pause;
        self.pause_join_diagnostics.last_decision = Some(decision);
    }

    fn establish_item(&mut self, item_id: String) {
        if self.current_item.is_none() {
            self.current_item = Some(item_id);
        }
    }

    fn accept_item(&mut self, item_id: Option<String>) -> bool {
        match (item_id, self.current_item.as_deref()) {
            (Some(item_id), Some(current)) if item_id != current => false,
            (Some(item_id), None) => {
                self.current_item = Some(item_id);
                true
            }
            _ => true,
        }
    }
}

#[cfg(test)]
fn join_transcript_segments(left: &str, right: &str) -> String {
    join_transcript_segments_with_pause(left, right, None).0
}

fn join_transcript_segments_with_pause(
    left: &str,
    right: &str,
    pause: Option<Duration>,
) -> (String, PauseJoinDecision) {
    let left = left.trim();
    let right = right.trim();
    if left.is_empty() {
        return (right.to_owned(), PauseJoinDecision::ExistingJoin);
    }
    if right.is_empty() {
        return (left.to_owned(), PauseJoinDecision::ExistingJoin);
    }
    if pause.is_some_and(|pause| pause >= PAUSE_SPACE_THRESHOLD) {
        return (format!("{left} {right}"), PauseJoinDecision::InsertedSpace);
    }
    let left_last = left.chars().next_back().unwrap_or_default();
    let right_first = right.chars().next().unwrap_or_default();
    if is_cjk(left_last) || is_cjk(right_first) {
        (format!("{left}{right}"), PauseJoinDecision::ExistingJoin)
    } else {
        (format!("{left} {right}"), PauseJoinDecision::ExistingJoin)
    }
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

fn handle_realtime_event(
    app: &AppHandle,
    settings: &nyvox_core::settings::VoiceInputSettings,
    event: RealtimeTranscriptEvent,
    transcript_state: &mut RealtimeTranscriptState,
    partials: &mut PartialTranscriptCoalescer,
    recognition_gen: &Arc<AtomicU64>,
    display_gen: u64,
    cancel_gen: &Arc<AtomicU64>,
    cancel_generation: u64,
) -> RealtimeEventOutcome {
    let owns_hud = recognition_gen.load(Ordering::SeqCst) == display_gen;
    let not_cancelled = cancel_gen.load(Ordering::SeqCst) == cancel_generation;
    match transcript_state.apply(event) {
        RealtimeTranscriptUpdate::Continue => RealtimeEventOutcome::Continue,
        RealtimeTranscriptUpdate::Preview(text) => {
            if owns_hud && not_cancelled && settings.partial_transcripts {
                partials.push(app, text);
            }
            RealtimeEventOutcome::Continue
        }
        RealtimeTranscriptUpdate::Final(text) => {
            if not_cancelled {
                if owns_hud {
                    partials.flush(app);
                }
                handle_final_text(app, settings, &text, recognition_gen, display_gen);
                RealtimeEventOutcome::Finished
            } else {
                // Session cancelled; stop without a terminal write.
                RealtimeEventOutcome::Failed(StableErrorCode::RealtimeProtocolError)
            }
        }
        RealtimeTranscriptUpdate::Failed(code) => RealtimeEventOutcome::Failed(code),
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
    display_gen: u64,
) {
    let owns_hud = recognition_gen.load(Ordering::SeqCst) == display_gen;
    let processed = BasicTextPostProcessor::default().process_final(
        text,
        TextProfile {
            language: settings.language,
            output_script: settings.output_script,
            auto_spacing: settings.auto_spacing,
            punctuation_width: settings.punctuation_width,
            ..TextProfile::default()
        },
    );
    if processed.is_empty {
        if owns_hud {
            emit(app, "state-transition", "empty", None, None, None);
        }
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
    let owns_hud = recognition_gen.load(Ordering::SeqCst) == display_gen;
    match insert_res.status {
        InsertionStatus::Inserted if owns_hud => emit(
            app,
            "final-transcript",
            "success",
            Some(processed.text),
            None,
            Some("session-inserted".to_owned()),
        ),
        InsertionStatus::CopiedToClipboard if owns_hud => emit(
            app,
            "final-transcript",
            "success",
            Some(processed.text),
            None,
            Some("session-copied".to_owned()),
        ),
        InsertionStatus::SkippedEmpty if owns_hud => {
            emit(app, "state-transition", "empty", None, None, None)
        }
        InsertionStatus::Failed(StableErrorCode::SecureInputBlocked) => {
            if owns_hud {
                emit_failure(app, StableErrorCode::SecureInputBlocked, &processed.text);
            }
        }
        InsertionStatus::Failed(other_code) => {
            if owns_hud {
                emit_failure(app, other_code, &processed.text);
            }
        }
        _ => {}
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
            active_context: None,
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
    // Pre-resolve device readiness so the first press skips enumeration.
    worker.prime_device_cache();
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
    /// Stateful capture cleanup for the buffered/batch path (canonical 16 kHz).
    /// Constructed fresh per session in [`Worker::begin_recording`]. The realtime
    /// worker owns its own cleaner so neither thread shares mutable DSP state.
    cleaner: CaptureAudioCleaner,
    /// Decides "did the user actually speak" from the RAW captured frames (before
    /// the cleaner's gain), so AGC can never make non-speech look like speech and a
    /// near-silent take is never sent to the recognizer.
    voiced_gate: VoicedDurationGate,
    stream: Option<cpal::Stream>,
    /// Pre-resolved input device + negotiated stream config, primed at startup so
    /// press-time capture skips device enumeration/negotiation. Refreshed only
    /// when the default input device changes. The mic is never held open here.
    device_cache: Option<CachedInputDevice>,
    mode: ActivationMode,
    recording: bool,
    tail_finalizing: bool,
    endpoint_host: String,
    last_level: Instant,
    seq: u64,
    next_session_id: u64,
    next_segment_id: u64,
    /// Bumped on new session so stale recognitions no longer own HUD/live-preview
    /// updates. Final text delivery is controlled by `cancel_gen`.
    recognition_gen: Arc<AtomicU64>,
    /// Bumped only on explicit cancellation so a newer recording does not discard
    /// an older recognition that is still finishing.
    cancel_gen: Arc<AtomicU64>,
    realtime_tx: Option<SyncSender<RealtimeCaptureCommand>>,
    realtime_degraded: Option<StableErrorCode>,
    realtime_preserved_text: String,
    /// True once finalization has been handed off to the realtime worker and we
    /// are awaiting its final transcript. If the realtime worker then reports a
    /// recoverable failure, the batch fallback runs against the still-buffered
    /// audio instead of failing the session.
    awaiting_realtime_final: bool,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
    callback_enqueue_samples: VecDeque<Duration>,
    callback_enqueue_p95: Option<Duration>,
    dropped_capture_frames: u64,
    /// Foreground app/window snapshot taken at recording start (before the HUD
    /// becomes the apparent target). Bounded L1/L2 metadata; used for diagnostics.
    active_context: nyvox_core::context::ActiveApplicationContext,
    /// Title-only context fragment derived from `active_context` and gated by the
    /// active-title sharing setting at snapshot time. `None` when not sent.
    context_title_prompt: Option<String>,
    /// Dev-only bundle (snapshot + delivery decision) attached to recorded session
    /// events for diagnostics. Recomputed each session in `begin_recording`.
    context_diagnostics: Option<ActiveContextDiagnostics>,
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
            cleaner: CaptureAudioCleaner::new(AudioSegment::CANONICAL_SAMPLE_RATE_HZ),
            voiced_gate: VoicedDurationGate::new(AudioSegment::CANONICAL_SAMPLE_RATE_HZ),
            stream: None,
            device_cache: None,
            mode: ActivationMode::PushToTalk,
            recording: false,
            tail_finalizing: false,
            endpoint_host: String::new(),
            last_level: Instant::now(),
            seq: 0,
            next_session_id: 1,
            next_segment_id: 1,
            recognition_gen: Arc::new(AtomicU64::new(0)),
            cancel_gen: Arc::new(AtomicU64::new(0)),
            realtime_tx: None,
            realtime_degraded: None,
            realtime_preserved_text: String::new(),
            awaiting_realtime_final: false,
            ingress_diagnostics,
            callback_enqueue_samples: VecDeque::with_capacity(128),
            callback_enqueue_p95: None,
            dropped_capture_frames: 0,
            active_context: nyvox_core::context::ActiveApplicationContext::unsupported(),
            context_title_prompt: None,
            context_diagnostics: None,
        }
    }

    fn on_command(&mut self, cmd: CaptureCommand) {
        match cmd {
            CaptureCommand::Pressed => self.on_pressed(),
            CaptureCommand::Released => self.on_released(),
            CaptureCommand::Cancel => self.on_cancel(),
            CaptureCommand::TailElapsed { session_id } => self.on_tail_elapsed(session_id),
            CaptureCommand::RealtimeFailed {
                display_gen,
                code,
                preserved_text,
            } => self.on_realtime_failed(display_gen, code, preserved_text),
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
        self.cancel_gen.fetch_add(1, Ordering::SeqCst);
        self.awaiting_realtime_final = false;
        if !self.recording {
            return;
        }
        self.recording = false;
        self.tail_finalizing = false;
        self.stream = None;
        self.realtime_preserved_text.clear();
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
    fn on_realtime_failed(
        &mut self,
        display_gen: u64,
        code: StableErrorCode,
        preserved_text: String,
    ) {
        if self.recognition_gen.load(Ordering::SeqCst) != display_gen {
            return;
        }
        self.realtime_tx = None;
        if !preserved_text.trim().is_empty() {
            self.realtime_preserved_text = preserved_text;
        }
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
        let mut canonical = match normalize_to_canonical_audio(SegmentId(0), samples, format) {
            Ok(segment) => segment,
            Err(_) => return,
        };
        // Feed the RAW frame (pre-cleaner) to the speech gate so the end-of-segment
        // "did the user speak" decision is made on real input energy, not on the
        // AGC-boosted signal.
        self.voiced_gate.push_frame(&canonical.pcm_i16);

        // HUD waveform reflects the RAW input loudness — captured here, before the
        // cleaner applies any gain — so AGC boosting never inflates the bar. Computed
        // only when we are about to emit (throttled by LEVEL_CADENCE).
        let now = Instant::now();
        let will_emit = now.duration_since(self.last_level) >= LEVEL_CADENCE;
        let raw_level = will_emit.then(|| normalize_level(rms_dbfs(&canonical.pcm_i16)));

        // Buffered/batch path: clean every frame but keep the whole utterance in
        // the buffer (leading/trailing silence is only attenuated, never dropped),
        // so the batch recognizer never loses spoken words. The returned gate state
        // drives whether the HUD bar is flattened (non-speech) below.
        let gate = self.cleaner.process_frame(&mut canonical.pcm_i16);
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

        if will_emit {
            self.last_level = now;
            // Show real input loudness while the gate is open; flatten it while the
            // gate is closed so the bar reflects "is my voice being captured" without
            // AGC inflation or showing pure background noise.
            let level = match gate {
                GateState::Open => raw_level.unwrap_or(0.0),
                GateState::Closed => 0.0,
            };
            let _ = self
                .session
                .emit_audio_level(level, self.buffer.total_recorded_duration());
            let mut payload = self.payload("audio-level", "recording");
            payload.normalized_level = Some(level);
            self.dispatch(payload);
        }

        if self.buffer.has_reached_max_recording() && !self.tail_finalizing {
            self.begin_final_tail();
        }
    }

    /// Best-effort device pre-resolution at startup so the first press does not
    /// pay enumeration/negotiation. A missing device here is fine — it is resolved
    /// on demand at press time. The mic is not opened.
    fn prime_device_cache(&mut self) {
        if self.device_cache.is_none() {
            self.device_cache = resolve_input_device().ok();
        }
    }

    /// Build and play the input stream, reusing the cached device + config when the
    /// default input device is unchanged. The cache is cheaply validated against
    /// the current default (name compare) and only re-resolved when it differs or
    /// is gone — there is no cpal device-change event to rely on. The mic is opened
    /// only here (press time), never held while idle.
    fn ensure_input_stream(&mut self) -> Result<cpal::Stream, StableErrorCode> {
        let current = current_default_input_id();
        let cache_valid = matches!(
            (&self.device_cache, &current),
            (Some(cache), Some(id)) if &cache.device_id == id
        );
        if !cache_valid {
            self.device_cache = Some(resolve_input_device()?);
        }
        let cache = self
            .device_cache
            .as_ref()
            .ok_or(StableErrorCode::DeviceUnavailable)?;
        open_input_stream_cached(
            cache,
            self.frame_tx.clone(),
            Arc::clone(&self.ingress_diagnostics),
        )
    }

    fn begin_recording(&mut self) {
        // A new session takes ownership of HUD/live-preview updates. It does not
        // cancel older in-flight recognition; those may still deliver final text.
        self.recognition_gen.fetch_add(1, Ordering::SeqCst);

        // Start the microphone warming up FIRST. CoreAudio input-unit startup is
        // the dominant onset latency, so the settings load + session setup below
        // run *while* the device warms up instead of delaying it. Frames captured
        // during warmup queue on `frame_tx` and are drained (into the buffer made
        // ready before this returns) by the worker loop after this call.
        let stream = match self.ensure_input_stream() {
            Ok(stream) => stream,
            Err(code) => {
                self.dispatch_failure(code);
                return;
            }
        };

        let settings = load_settings(&self.app);
        // Snapshot the foreground app/window once, before the HUD becomes the
        // apparent target. Best-effort: never blocks or fails the session. The
        // title fragment is gated here by the active-title sharing setting.
        let active_context = crate::platform::active_application_context();
        self.context_title_prompt =
            active_context.context_prompt_if_shared(settings.share_active_window_title);
        self.active_context = active_context;
        self.mode = settings.activation_mode;
        self.endpoint_host = sanitize_endpoint_host(&settings.endpoint_base_url);
        self.session = CoreVoiceCaptureSession::new(SessionId(self.next_session_id));
        self.next_session_id += 1;
        self.session.set_activation_mode(self.mode);
        self.buffer = BoundedAudioBuffer::new(to_capture_limits(&settings.capture_limits));
        // A fresh cleaner per session so the noise floor, gate, and AGC gain do
        // not carry over from a prior recording. Canonical buffered rate is 16 kHz.
        self.cleaner = CaptureAudioCleaner::new(AudioSegment::CANONICAL_SAMPLE_RATE_HZ);
        // Reset the raw-energy speech gate for the new session.
        self.voiced_gate.reset();
        self.realtime_degraded = None;
        self.realtime_preserved_text.clear();
        self.awaiting_realtime_final = false;
        self.callback_enqueue_samples.clear();
        self.callback_enqueue_p95 = None;
        self.dropped_capture_frames = 0;
        self.ingress_diagnostics
            .dropped_frames
            .store(0, Ordering::Relaxed);
        let gen = self.recognition_gen.load(Ordering::SeqCst);
        let cancel_generation = self.cancel_gen.load(Ordering::SeqCst);
        // Pick the path from the persisted profile + the user's path preference
        // (D6). Realtime is used only when a fresh profile proves it AND it is
        // preferred (or is the only proven path). When the profile is stale/unknown
        // we fall back to the robust batch path rather than forcing the fragile
        // realtime worker — capability is re-resolved on the next connect. The
        // default robust batch+SSE path skips the realtime worker entirely.
        let profile = settings.fresh_profile();
        let use_realtime = profile.is_known() && profile.prefers_realtime(settings.path_preference);
        // Record how the title context prompt will be delivered for this session
        // (path/shape-aware) so developer diagnostics can show sent vs omitted.
        let delivery = compute_context_delivery(
            &self.active_context,
            settings.share_active_window_title,
            self.context_title_prompt.as_deref(),
            use_realtime,
            profile.realtime_shape,
        );
        self.context_diagnostics = Some(ActiveContextDiagnostics::from_capture(
            &self.active_context,
            &delivery,
            if use_realtime { "realtime" } else { "robust" },
            use_realtime.then(|| profile.realtime_shape.as_str()),
            &settings.model,
        ));
        self.realtime_tx = if use_realtime {
            let warm_session = current_credential(&self.app).and_then(|credential| {
                take_warmed_realtime_session(&self.app, &settings, &credential)
            });
            Some(spawn_realtime_recognition(
                self.app.clone(),
                self.control_tx.clone(),
                gen,
                Arc::clone(&self.recognition_gen),
                cancel_generation,
                Arc::clone(&self.cancel_gen),
                warm_session,
                self.context_title_prompt.clone(),
            ))
        } else {
            None
        };

        self.stream = Some(stream);
        let _ = VoiceCaptureSession::start(&mut self.session);
        self.recording = true;
        self.tail_finalizing = false;
        self.last_level = Instant::now();
        let mut payload = self.payload("state-transition", "recording");
        payload.endpoint_host = Some(self.endpoint_host.clone());
        self.dispatch(payload);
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

        // Decide on RAW captured energy (accumulated during the session), not the
        // cleaned/AGC'd buffer: a near-silent or transient-only take is not sent to
        // the recognizer, so it can never come back as an echoed prompt.
        if self.voiced_gate.is_speech() {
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
        let segment = self.buffer.segment_with_context(
            SegmentId(self.next_segment_id),
            Duration::ZERO,
            total,
        );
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
        let cancel_generation = self.cancel_gen.load(Ordering::SeqCst);
        spawn_recognition(
            self.app.clone(),
            segment,
            gen,
            Arc::clone(&self.recognition_gen),
            cancel_generation,
            Arc::clone(&self.cancel_gen),
            self.realtime_preserved_text.clone(),
            self.context_title_prompt.clone(),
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
        payload.message = Some("session-rerecognizing".to_owned());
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
            active_context: None,
        }
    }

    fn dispatch(&mut self, mut payload: SessionEventPayload) {
        self.seq += 1;
        payload.sequence = self.seq;
        // Attach the session's bounded active-context bundle to recorded
        // (non-audio-level) events so developer diagnostics can show what was
        // captured and how the title context prompt was delivered. Audio-level
        // events are high-frequency and filtered out of diagnostics, so they
        // never carry the bundle.
        if payload.kind != "audio-level" && payload.active_context.is_none() {
            payload.active_context = self.context_diagnostics.clone();
        }
        dispatch_session_event(&self.app, payload);
    }
}

/// Open the default input device and start a stream that forwards i16 frames.
/// Pre-resolved input-device readiness: the device handle, its negotiated stream
/// config + sample format, the canonical capture format, and the device name used
/// to cheaply detect a default-device change. Caching this lets press-time capture
/// skip enumeration + config negotiation. Holding the device handle does NOT open
/// the mic — only `build_input_stream` + `play` (at press time) do.
struct CachedInputDevice {
    device: cpal::Device,
    config: cpal::StreamConfig,
    sample_format: SampleFormat,
    format: CapturedAudioFormat,
    /// Stable device id (persists across reconnects) used to cheaply detect a
    /// default-input-device change at press time.
    device_id: String,
}

/// Enumerate the default input device and negotiate its stream config. This is the
/// work the cache exists to avoid repeating per press.
fn resolve_input_device() -> Result<CachedInputDevice, StableErrorCode> {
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
    let device_id = device.id().map(|id| id.to_string()).unwrap_or_default();

    Ok(CachedInputDevice {
        device,
        config,
        sample_format,
        format,
        device_id,
    })
}

/// The current default input device's stable id, used to cheaply validate the
/// cache. `None` when there is no input device.
fn current_default_input_id() -> Option<String> {
    cpal::default_host()
        .default_input_device()
        .and_then(|device| device.id().ok())
        .map(|id| id.to_string())
}

/// Build + play the capture stream from a cached device/config.
fn open_input_stream_cached(
    cache: &CachedInputDevice,
    tx: SyncSender<CaptureFrame>,
    ingress_diagnostics: Arc<CaptureIngressDiagnostics>,
) -> Result<cpal::Stream, StableErrorCode> {
    let device = &cache.device;
    let config = &cache.config;
    let format = cache.format;

    let stream = match cache.sample_format {
        SampleFormat::I16 => build_stream::<i16>(device, config, format, tx, ingress_diagnostics),
        SampleFormat::I32 => build_stream::<i32>(device, config, format, tx, ingress_diagnostics),
        SampleFormat::I8 => build_stream::<i8>(device, config, format, tx, ingress_diagnostics),
        SampleFormat::U16 => build_stream::<u16>(device, config, format, tx, ingress_diagnostics),
        SampleFormat::F32 => build_stream::<f32>(device, config, format, tx, ingress_diagnostics),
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

    mod context_delivery {
        use super::*;
        use nyvox_core::context::{
            ActiveApplicationContext, ContextCaptureStatus, FocusedElementContext,
            PromptOmissionReason,
        };

        fn ctx_with_title(title: &str) -> ActiveApplicationContext {
            ActiveApplicationContext {
                platform: "macos".to_owned(),
                app_name: Some("Safari".to_owned()),
                app_identity: Some("com.apple.Safari".to_owned()),
                pid: Some(321),
                current_title: Some(title.to_owned()),
                focused: FocusedElementContext::default(),
                status: ContextCaptureStatus::Captured,
                fallback_reason: None,
                target_is_nyvox: false,
            }
        }

        #[test]
        fn batch_with_sharing_sends_title() {
            let ctx = ctx_with_title("Docs");
            let title = ctx.context_prompt_if_shared(true);
            let d = compute_context_delivery(&ctx, true, title.as_deref(), false, RealtimeShape::None);
            assert!(d.sent && d.supported);
            assert_eq!(
                d.sent_fragment.as_deref(),
                Some("User is currently using voice input in:\nApp: Safari\nTitle: Docs")
            );
        }

        #[test]
        fn sharing_disabled_omits_with_reason() {
            let ctx = ctx_with_title("Docs");
            // Sharing off → the context fragment is None and delivery is omitted.
            let title = ctx.context_prompt_if_shared(false);
            let d = compute_context_delivery(&ctx, false, title.as_deref(), false, RealtimeShape::None);
            assert!(!d.sent);
            assert_eq!(d.omission_reason, Some(PromptOmissionReason::SharingDisabled));
        }

        #[test]
        fn realtime_server_vad_sends_but_continuous_omits() {
            let ctx = ctx_with_title("Secret");
            let title = ctx.context_prompt_if_shared(true);
            let vad =
                compute_context_delivery(&ctx, true, title.as_deref(), true, RealtimeShape::ServerVad);
            assert!(vad.sent && vad.supported);

            let cont = compute_context_delivery(
                &ctx,
                true,
                title.as_deref(),
                true,
                RealtimeShape::Continuous,
            );
            assert!(!cont.sent && !cont.supported);
            assert_eq!(
                cont.omission_reason,
                Some(PromptOmissionReason::RealtimeContinuousUnsupported)
            );
        }

        #[test]
        fn nyvox_target_and_missing_title_omit() {
            let nyvox = ActiveApplicationContext::nyvox_target("macos");
            let d = compute_context_delivery(&nyvox, true, None, false, RealtimeShape::None);
            assert_eq!(d.omission_reason, Some(PromptOmissionReason::TargetIsNyvox));

            let empty = ActiveApplicationContext::unavailable(
                "macos",
                nyvox_core::context::ContextFallbackReason::NoForegroundTarget,
            );
            let d2 = compute_context_delivery(&empty, true, None, false, RealtimeShape::None);
            assert_eq!(d2.omission_reason, Some(PromptOmissionReason::NoTitle));
        }
    }

    #[test]
    fn recognition_path_streams_follows_profile_and_fallback_role() {
        use nyvox_core::settings::RealtimeShape;
        // Unknown/stale profile → attempt SSE (rely on runtime downgrade).
        let unknown = EndpointProfile::unknown();
        assert!(recognition_path_streams(&unknown, true));

        // Primary proves SSE → stream.
        let sse = EndpointProfile {
            resolved: true,
            batch_supported: true,
            sse_supported: true,
            ..EndpointProfile::default()
        };
        assert!(recognition_path_streams(&sse, true));

        // Primary proves batch but no SSE (whisper-1) → plain batch.
        let no_sse = EndpointProfile {
            resolved: true,
            batch_supported: true,
            sse_supported: false,
            ..EndpointProfile::default()
        };
        assert!(!recognition_path_streams(&no_sse, true));

        // Fallback-model recovery (primary has no batch path) → always plain
        // batch, regardless of the primary profile.
        let realtime_only = EndpointProfile {
            resolved: true,
            realtime_supported: true,
            realtime_shape: RealtimeShape::Continuous,
            ..EndpointProfile::default()
        };
        assert!(!recognition_path_streams(&realtime_only, false));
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
    fn cancelled_session_drops_realtime_failure() {
        // A recoverable code on a cancelled generation must neither emit a
        // terminal failure nor trigger a second (batch) terminal outcome.
        assert_eq!(
            decide_realtime_failure(StableErrorCode::RealtimeProtocolError, 3, 4),
            RealtimeFailureAction::Drop,
        );
    }

    #[test]
    fn newer_session_keeps_old_final_delivery_but_takes_hud() {
        let state = recognition_generation_state(3, 4, 9, 9);
        assert!(!state.owns_hud);
        assert!(state.can_deliver_final);
    }

    #[test]
    fn explicit_cancel_blocks_old_final_delivery() {
        let state = recognition_generation_state(3, 4, 9, 10);
        assert!(!state.owns_hud);
        assert!(!state.can_deliver_final);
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
        let capacity = REALTIME_QUEUE_CAPACITY;
        assert!(capacity > 0);
        assert!(capacity <= 128);
    }

    #[test]
    fn capture_frame_queue_capacity_is_bounded() {
        let capacity = CAPTURE_FRAME_QUEUE_CAPACITY;
        assert!(capacity > 0);
        assert!(capacity <= 256);
    }

    #[test]
    fn partial_cadence_is_bounded_for_hud_smoothness() {
        assert!(PARTIAL_CADENCE >= Duration::from_millis(80));
        assert!(PARTIAL_CADENCE <= Duration::from_millis(120));
    }

    #[test]
    fn realtime_state_accepts_segment_item_from_first_delta() {
        let mut state = RealtimeTranscriptState::default();

        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Delta {
                item_id: Some("item_1".to_owned()),
                text: "hello".to_owned(),
                sequence: 1,
            }),
            RealtimeTranscriptUpdate::Preview("hello".to_owned())
        );
        assert_eq!(state.current_item.as_deref(), Some("item_1"));
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Delta {
                item_id: Some("other".to_owned()),
                text: " ignored".to_owned(),
                sequence: 2,
            }),
            RealtimeTranscriptUpdate::Continue
        );
        assert_eq!(state.current_segment, "hello");
    }

    #[test]
    fn realtime_state_accumulates_segments_with_cjk_aware_join() {
        let mut state = RealtimeTranscriptState::default();

        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Committed {
                item_id: "item_1".to_owned(),
            }),
            RealtimeTranscriptUpdate::Continue
        );
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Completed {
                item_id: Some("item_1".to_owned()),
                transcript: "你好".to_owned(),
            }),
            RealtimeTranscriptUpdate::Preview("你好".to_owned())
        );
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Delta {
                item_id: Some("item_2".to_owned()),
                text: "world".to_owned(),
                sequence: 2,
            }),
            RealtimeTranscriptUpdate::Preview("你好world".to_owned())
        );
        assert_eq!(join_transcript_segments("hello", "world"), "hello world");
    }

    #[test]
    fn realtime_state_preserves_cjk_join_for_short_pause() {
        let mut state = RealtimeTranscriptState::default();
        let started = Instant::now();

        assert_eq!(
            state.apply_at(
                RealtimeTranscriptEvent::Completed {
                    item_id: None,
                    transcript: "我先看這個".to_owned(),
                },
                started
            ),
            RealtimeTranscriptUpdate::Preview("我先看這個".to_owned())
        );
        assert_eq!(
            state.apply_at(
                RealtimeTranscriptEvent::Completed {
                    item_id: None,
                    transcript: "然後部署".to_owned(),
                },
                started + PAUSE_SPACE_THRESHOLD - Duration::from_millis(1)
            ),
            RealtimeTranscriptUpdate::Preview("我先看這個然後部署".to_owned())
        );
        assert_eq!(
            state.pause_join_diagnostics().last_decision,
            Some(PauseJoinDecision::ExistingJoin)
        );
    }

    #[test]
    fn realtime_state_inserts_space_for_threshold_pause() {
        let mut state = RealtimeTranscriptState::default();
        let started = Instant::now();

        let _ = state.apply_at(
            RealtimeTranscriptEvent::Completed {
                item_id: None,
                transcript: "我先看這個".to_owned(),
            },
            started,
        );
        assert_eq!(
            state.apply_at(
                RealtimeTranscriptEvent::Completed {
                    item_id: None,
                    transcript: "然後部署".to_owned(),
                },
                started + PAUSE_SPACE_THRESHOLD
            ),
            RealtimeTranscriptUpdate::Preview("我先看這個 然後部署".to_owned())
        );
        assert_eq!(
            state.pause_join_diagnostics(),
            PauseJoinDiagnostics {
                existing_join_count: 0,
                inserted_space_count: 1,
                last_pause: Some(PAUSE_SPACE_THRESHOLD),
                last_decision: Some(PauseJoinDecision::InsertedSpace),
            }
        );
    }

    #[test]
    fn realtime_state_inserts_space_for_long_pause_without_punctuation() {
        let mut state = RealtimeTranscriptState::default();
        let started = Instant::now();

        let _ = state.apply_at(
            RealtimeTranscriptEvent::Completed {
                item_id: None,
                transcript: "今天先處理 issue".to_owned(),
            },
            started,
        );
        assert_eq!(
            state.apply_at(
                RealtimeTranscriptEvent::Completed {
                    item_id: None,
                    transcript: "然後再看部署".to_owned(),
                },
                started + PAUSE_SPACE_THRESHOLD + Duration::from_millis(500)
            ),
            RealtimeTranscriptUpdate::Preview("今天先處理 issue 然後再看部署".to_owned())
        );
    }

    #[test]
    fn realtime_state_uses_pause_spacing_for_in_flight_preview() {
        let mut state = RealtimeTranscriptState::default();
        let started = Instant::now();

        let _ = state.apply_at(
            RealtimeTranscriptEvent::Completed {
                item_id: None,
                transcript: "我先看這個".to_owned(),
            },
            started,
        );
        assert_eq!(
            state.apply_at(
                RealtimeTranscriptEvent::Delta {
                    item_id: Some("item_2".to_owned()),
                    text: "然後部署".to_owned(),
                    sequence: 1,
                },
                started + PAUSE_SPACE_THRESHOLD
            ),
            RealtimeTranscriptUpdate::Preview("我先看這個 然後部署".to_owned())
        );
    }

    #[test]
    fn realtime_state_finalizes_once_on_release_commit_completion() {
        let mut state = RealtimeTranscriptState::default();

        let _ = state.apply(RealtimeTranscriptEvent::Completed {
            item_id: None,
            transcript: "first".to_owned(),
        });
        state.begin_finalizing();
        let _ = state.apply(RealtimeTranscriptEvent::Committed {
            item_id: "final".to_owned(),
        });
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Completed {
                item_id: Some("old".to_owned()),
                transcript: "stale".to_owned(),
            }),
            RealtimeTranscriptUpdate::Continue
        );
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Completed {
                item_id: Some("final".to_owned()),
                transcript: "done".to_owned(),
            }),
            RealtimeTranscriptUpdate::Final("first done".to_owned())
        );
        assert!(state.finalized);
    }

    #[test]
    fn realtime_state_finalizes_when_completed_precedes_commit() {
        // server-vad providers can flush the trailing segment's Completed before
        // (or instead of) the buffer-committed acknowledgement. Finalize must still
        // terminate rather than wait for a Committed that may never arrive.
        let mut state = RealtimeTranscriptState::default();
        let _ = state.apply(RealtimeTranscriptEvent::Delta {
            item_id: Some("seg".to_owned()),
            text: "hello".to_owned(),
            sequence: 1,
        });
        state.begin_finalizing();
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Completed {
                item_id: Some("seg".to_owned()),
                transcript: "hello world".to_owned(),
            }),
            RealtimeTranscriptUpdate::Final("hello world".to_owned())
        );
        assert!(state.finalized);
    }

    #[test]
    fn realtime_state_preserves_accumulated_text_for_failures() {
        let mut state = RealtimeTranscriptState::default();
        let _ = state.apply(RealtimeTranscriptEvent::Completed {
            item_id: None,
            transcript: "already done".to_owned(),
        });
        let _ = state.apply(RealtimeTranscriptEvent::Delta {
            item_id: Some("item_2".to_owned()),
            text: "now".to_owned(),
            sequence: 1,
        });

        assert_eq!(state.preserved_text(), "already done now");
        assert_eq!(
            state.apply(RealtimeTranscriptEvent::Closed),
            RealtimeTranscriptUpdate::Failed(StableErrorCode::RealtimeProtocolError)
        );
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
