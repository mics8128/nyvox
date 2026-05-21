# voice-recognition-runtime Specification

## Purpose
Defines runtime transcription through the configured recognition engine, including realtime commit, fallback, and error reporting behavior.
## Requirements
### Requirement: Captured audio is transcribed via the configured engine
The system SHALL transcribe a completed capture using the configured OpenAI-compatible engine, built from the persisted settings and stored credential.

#### Scenario: Segment handed to recognition
- **WHEN** capture stops with speech above the minimum duration
- **THEN** the runtime commits the realtime input buffer already receiving captured audio for the configured endpoint, model, and credential rather than starting recognition only after building a completed batch upload

#### Scenario: Missing configuration or credential
- **WHEN** transcription is requested but the endpoint/model is unset or no credential is available
- **THEN** the runtime reports a configuration/credential-missing failure on the HUD and does not attempt a request that cannot succeed

#### Scenario: Recognition does not block capture
- **WHEN** transcription is running
- **THEN** the capture runtime remains responsive to new hotkey activations and cancellation; transcription runs off the capture worker

#### Scenario: Realtime stream starts with capture
- **WHEN** an optimized voice input session enters recording
- **THEN** the runtime starts the realtime transcription stream before or alongside microphone capture and forwards normalized audio frames to it while recording continues

#### Scenario: Realtime stream not ready immediately
- **WHEN** microphone capture begins before the realtime stream is ready
- **THEN** the runtime buffers early audio in order within a bounded local buffer and appends it when the stream becomes ready, or fails/downgrades with a stable backpressure status if the buffer budget is exceeded

#### Scenario: Stop enters tail finalization
- **WHEN** the user releases push-to-talk or toggles recording off during an optimized session
- **THEN** the runtime enters a tail-finalizing state, keeps appending microphone audio for exactly 0.35 seconds, and then commits the trailing realtime input buffer to flush the final turn segment

### Requirement: Streaming partial transcripts feed the HUD
The system SHALL surface streaming partial transcripts on the HUD when partial transcripts are enabled.

#### Scenario: Partials enabled
- **WHEN** partial transcripts are enabled and the provider streams deltas
- **THEN** the HUD shows the cumulative recognized text as it arrives during recording or finalization — completed turn segments plus the in-flight segment's deltas — without exposing raw diagnostic metadata or secrets

#### Scenario: Provider emits deltas rapidly
- **WHEN** streaming deltas arrive faster than the HUD can render smoothly
- **THEN** the runtime coalesces partials and emits HUD updates at a bounded cadence while preserving the latest available cumulative text

#### Scenario: Partials disabled or batch-only provider
- **WHEN** partial transcripts are disabled, or the provider is batch-only / downgrades from streaming
- **THEN** the runtime reports that optimized streaming is unavailable and the HUD shows the appropriate blocked, downgraded, or non-optimized state without implying live partial text

### Requirement: Final transcript is post-processed and shown
The system SHALL post-process the final transcript and present the result on the HUD. Text insertion is out of scope for this capability.

#### Scenario: Successful transcription
- **WHEN** streaming transcription finalizes on release with non-empty accumulated text
- **THEN** the runtime accumulates the completed turn segments of the session, post-processes the full accumulated transcript exactly once after the release-time commit completes, and displays it on the HUD success state before the HUD hides; intermediate segment-completed events during capture update the live preview but do not finalize or post-process

#### Scenario: Empty transcript
- **WHEN** streaming transcription completes but produces empty final text
- **THEN** the HUD shows a non-error empty-input outcome and does not present a failure

#### Scenario: Insertion explicitly deferred
- **WHEN** a final transcript is produced in this capability
- **THEN** the runtime does not type or paste the text into any application; it only displays the result (insertion is a later capability)

### Requirement: Recognition failures and cancellation are handled
The system SHALL handle recognition errors and user cancellation without losing displayed partial text or leaving the HUD stuck.

#### Scenario: Recognition fails after partials
- **WHEN** recognition fails after partial text was shown
- **THEN** the HUD preserves the last partial text and reports a stable recognition error without claiming success

#### Scenario: Recognition fails before any text
- **WHEN** recognition fails before any transcript is produced
- **THEN** the HUD reports a stable error (e.g., auth, network, timeout) and returns to idle on dismissal

#### Scenario: Cancelled during recognition
- **WHEN** the user explicitly cancels while recognition is in flight
- **THEN** the in-flight recognition result is discarded and does not update the HUD

#### Scenario: New session starts during recognition
- **WHEN** the user starts a new voice session while an earlier recognition is still in flight
- **THEN** the earlier recognition remains allowed to deliver its final text, while its partials and terminal HUD states do not overwrite the newer session's HUD

### Requirement: Recognition diagnostics are recorded
The system SHALL record privacy-preserving recognition diagnostics from the engine.

#### Scenario: After a recognition attempt
- **WHEN** a transcription attempt completes or fails
- **THEN** the runtime records timing/retry/downgrade/rate-limit diagnostics from the engine without storing raw audio, API keys, or target application text

#### Scenario: Optimized streaming path measured
- **WHEN** the optimized streaming path is used for a completed capture
- **THEN** the runtime records session-start, realtime-ready, first-audio-append, first-delta, stop-signal, tail-complete, commit, committed-item, final-event, post-processing-complete, insertion-complete, queue-health, resample-cost, and HUD-emitted timings where applicable

### Requirement: Realtime turn segments use pause-aware spacing
The system SHALL join completed realtime turn segments using the observed pause between segment completions. Pauses shorter than the configured pause-spacing threshold SHALL preserve the existing character-aware join behavior. Pauses at or above the configured pause-spacing threshold SHALL join the two non-empty segments with exactly one ASCII space. This requirement SHALL apply only to realtime turn segment accumulation and SHALL NOT add automatic punctuation, newlines, or batch transcript changes.

#### Scenario: Short pause preserves existing join behavior
- **WHEN** a realtime session completes one turn segment and then completes the next turn segment before the pause-spacing threshold is reached
- **THEN** the runtime joins the segments using the existing character-aware join behavior

#### Scenario: Long pause inserts a space
- **WHEN** a realtime session completes one turn segment and then completes the next turn segment at or after the pause-spacing threshold
- **THEN** the runtime joins the two non-empty segments with exactly one ASCII space between them

#### Scenario: Long pause does not add punctuation
- **WHEN** a realtime segment join is triggered by a pause at or above the pause-spacing threshold
- **THEN** the runtime MUST NOT infer or insert a comma, period, question mark, newline, or other punctuation from the pause

#### Scenario: Explicit spoken punctuation remains separate
- **WHEN** the recognition result contains explicit spoken punctuation tokens handled by post-processing
- **THEN** pause-aware spacing does not disable or replace the existing spoken-punctuation conversion behavior

#### Scenario: Batch transcript unaffected
- **WHEN** a session uses a batch recognition path or receives a single final transcript from a non-realtime path
- **THEN** the pause-aware realtime segment join rule is not applied to that transcript

