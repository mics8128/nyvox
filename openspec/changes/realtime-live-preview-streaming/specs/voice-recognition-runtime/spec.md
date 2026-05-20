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
- **THEN** the runtime enters a tail-finalizing state, keeps appending microphone audio for exactly 1.2 seconds, and then commits the trailing realtime input buffer to flush the final turn segment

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
