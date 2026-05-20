## MODIFIED Requirements

### Requirement: Optimized voice input uses verified realtime streaming
The system SHALL treat the optimized voice input flow as realtime-streaming-required and SHALL use a verified streaming-capable OpenAI-compatible configuration before reporting the optimized flow as ready.

#### Scenario: Streaming configuration verified
- **WHEN** the saved endpoint, model, language, and credential pass the streaming capability check
- **THEN** the optimized flow is marked ready and production dictation opens a realtime transcription stream at recording start for that configuration

#### Scenario: Only multipart SSE verified
- **WHEN** the saved configuration supports multipart transcription with SSE but has not passed realtime audio append and commit verification
- **THEN** the optimized flow remains not ready and diagnostics classify the provider as `batch+sse` rather than `realtime`

#### Scenario: Streaming configuration not verified
- **WHEN** the saved configuration is missing, the credential is unavailable, or the provider cannot prove streaming behavior
- **THEN** the optimized flow is not marked ready and diagnostics report a stable blocked or downgraded status instead of claiming streaming readiness

#### Scenario: Recording starts
- **WHEN** an optimized voice input session enters recording
- **THEN** the system opens the realtime recognition stream with provider turn detection enabled and begins appending microphone audio frames while capture continues

#### Scenario: Stop signal with tail
- **WHEN** the user releases push-to-talk, toggles recording off, or otherwise normal-finalizes the session
- **THEN** the system continues appending the required 1.2-second tail audio, commits the trailing realtime input buffer, waits for the final segment's completed transcript, and finalizes the accumulated transcript of all turn segments exactly once

#### Scenario: Batch response to streaming request
- **WHEN** a provider accepts a recognition request with streaming requested but returns a plain batch JSON response instead of streaming events
- **THEN** the system treats the optimized streaming check as failed and records a provider compatibility warning without presenting the request as a streaming success

### Requirement: Live preview availability follows detected capability
The system SHALL make live partial-transcript preview availability follow the detected capability rather than a separate user preference.

#### Scenario: Realtime path shows live preview
- **WHEN** a session runs on the realtime path
- **THEN** the HUD shows cumulative live partial-transcript preview while the user is still speaking as recognition streams turn segments, not only at finalization

#### Scenario: Batch path shows no live-while-speaking preview
- **WHEN** a session runs on the batch path
- **THEN** the HUD shows a waiting/recognizing state without implying live-while-speaking partial text, and there is no user setting that claims to enable live preview on a non-streaming provider
