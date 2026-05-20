# voice-recognition-runtime Specification

## Purpose
TBD - created by archiving change wire-recognition-streaming. Update Purpose after archive.
## Requirements
### Requirement: Captured audio is transcribed via the configured engine
The system SHALL transcribe a completed capture using the configured OpenAI-compatible engine, built from the persisted settings and stored credential.

#### Scenario: Segment handed to recognition
- **WHEN** capture stops with speech above the minimum duration
- **THEN** the runtime transcribes the assembled audio segment using the configured endpoint, model, and credential, rather than discarding it

#### Scenario: Missing configuration or credential
- **WHEN** transcription is requested but the endpoint/model is unset or no credential is available
- **THEN** the runtime reports a configuration/credential-missing failure on the HUD and does not attempt a request that cannot succeed

#### Scenario: Recognition does not block capture
- **WHEN** transcription is running
- **THEN** the capture runtime remains responsive to new hotkey activations and cancellation; transcription runs off the capture worker

### Requirement: Streaming partial transcripts feed the HUD
The system SHALL surface streaming partial transcripts on the HUD when partial transcripts are enabled.

#### Scenario: Partials enabled
- **WHEN** partial transcripts are enabled and the provider streams deltas
- **THEN** the HUD shows the latest stable partial transcript text as it arrives, without exposing raw diagnostic metadata or secrets

#### Scenario: Partials disabled or batch-only provider
- **WHEN** partial transcripts are disabled, or the provider is batch-only / downgrades from streaming
- **THEN** the runtime falls back to a batch transcription and the HUD shows a waiting/transcribing state without implying live partial text

### Requirement: Final transcript is post-processed and shown
The system SHALL post-process the final transcript and present the result on the HUD. Text insertion is out of scope for this capability.

#### Scenario: Successful transcription
- **WHEN** transcription completes with non-empty text
- **THEN** the final text is post-processed (Traditional-Chinese-first, mixed zh/en formatting) and displayed on the HUD success state before the HUD hides

#### Scenario: Empty transcript
- **WHEN** transcription completes but produces empty final text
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
- **WHEN** the user cancels (or starts a new session) while recognition is in flight
- **THEN** the in-flight recognition result is discarded and does not update the HUD, and the HUD reflects the cancellation/new session instead

### Requirement: Recognition diagnostics are recorded
The system SHALL record privacy-preserving recognition diagnostics from the engine.

#### Scenario: After a recognition attempt
- **WHEN** a transcription attempt completes or fails
- **THEN** the runtime records timing/retry/downgrade/rate-limit diagnostics from the engine without storing raw audio, API keys, or target application text

