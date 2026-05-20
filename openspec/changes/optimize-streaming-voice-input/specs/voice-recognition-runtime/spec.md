## MODIFIED Requirements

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
- **THEN** the runtime enters a tail-finalizing state, keeps appending microphone audio for exactly 1.2 seconds, and then commits the realtime input buffer

### Requirement: Streaming partial transcripts feed the HUD
The system SHALL surface streaming partial transcripts on the HUD when partial transcripts are enabled.

#### Scenario: Partials enabled
- **WHEN** partial transcripts are enabled and the provider streams deltas
- **THEN** the HUD shows the latest stable partial transcript text as it arrives during recording or finalization, without exposing raw diagnostic metadata or secrets

#### Scenario: Provider emits deltas rapidly
- **WHEN** streaming deltas arrive faster than the HUD can render smoothly
- **THEN** the runtime coalesces partials and emits HUD updates at a bounded cadence while preserving the latest available text

#### Scenario: Partials disabled or batch-only provider
- **WHEN** partial transcripts are disabled, or the provider is batch-only / downgrades from streaming
- **THEN** the runtime reports that optimized streaming is unavailable and the HUD shows the appropriate blocked, downgraded, or non-optimized state without implying live partial text

### Requirement: Final transcript is post-processed and shown
The system SHALL post-process the final transcript and present the result on the HUD. Text insertion is out of scope for this capability.

#### Scenario: Successful transcription
- **WHEN** streaming transcription completes with non-empty text
- **THEN** the final text is post-processed exactly once as soon as the completed event arrives and displayed on the HUD success state before the HUD hides

#### Scenario: Empty transcript
- **WHEN** streaming transcription completes but produces empty final text
- **THEN** the HUD shows a non-error empty-input outcome and does not present a failure

#### Scenario: Insertion explicitly deferred
- **WHEN** a final transcript is produced in this capability
- **THEN** the runtime does not type or paste the text into any application; it only displays the result (insertion is a later capability)

### Requirement: Recognition diagnostics are recorded
The system SHALL record privacy-preserving recognition diagnostics from the engine.

#### Scenario: After a recognition attempt
- **WHEN** a transcription attempt completes or fails
- **THEN** the runtime records timing/retry/downgrade/rate-limit diagnostics from the engine without storing raw audio, API keys, or target application text

#### Scenario: Optimized streaming path measured
- **WHEN** the optimized streaming path is used for a completed capture
- **THEN** the runtime records session-start, realtime-ready, first-audio-append, first-delta, stop-signal, tail-complete, commit, committed-item, final-event, post-processing-complete, insertion-complete, queue-health, resample-cost, and HUD-emitted timings where applicable
