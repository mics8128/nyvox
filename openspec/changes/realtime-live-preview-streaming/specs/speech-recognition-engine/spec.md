## MODIFIED Requirements

### Requirement: Streaming partial transcript path
The system SHALL provide streaming recognition paths that emit partial transcript deltas and SHALL distinguish verified realtime or SSE streaming behavior from batch fallback.

#### Scenario: Streaming supported by provider
- **WHEN** the configured backend and model support server-sent streaming and partial-transcript display is enabled
- **THEN** the engine emits partial transcript events to the session as deltas arrive, plus a final completed event when the stream ends

#### Scenario: Realtime transcription supported by provider
- **WHEN** the configured backend and realtime model support realtime transcription and optimized streaming is enabled
- **THEN** the engine accepts appended audio frames during capture, configures provider turn detection so transcript deltas stream while audio is still being captured (one or more provider-detected segments per session), and emits a completed event for each segment

#### Scenario: Streaming not supported by provider
- **WHEN** the configured backend or model does not support streaming, or the user has explicitly disabled the optimized streaming flow
- **THEN** the engine reports a streaming-unavailable or downgraded state before using any batch-only path and does not present the request as an optimized streaming session

#### Scenario: Streaming fails mid-session
- **WHEN** a streaming recognition request fails after partial deltas have been emitted
- **THEN** the engine reports a stable streaming error code while preserving any partial transcript already delivered to the session

#### Scenario: Streaming request returns batch-shaped response
- **WHEN** the backend requests streaming but the provider returns a non-streaming batch response shape
- **THEN** the engine records a provider compatibility failure for the optimized streaming path and does not count the request as streaming-capable

### Requirement: Realtime transcription audio contract
The system SHALL define a realtime transcription engine contract that supports opening a session, appending audio frames during capture, receiving transcript deltas across one or more provider-detected turn segments, committing the input buffer to flush the trailing segment, and closing the session.

#### Scenario: Realtime session opened
- **WHEN** an optimized voice input session starts recording with a realtime-capable provider
- **THEN** the engine opens a realtime transcription session using the saved endpoint, realtime model, language, and credential and reports connection readiness or a stable failure

#### Scenario: Realtime endpoint derived
- **WHEN** the engine opens a realtime transcription session
- **THEN** it derives the realtime endpoint separately from the multipart transcription URL and records sanitized endpoint metadata for diagnostics

#### Scenario: Realtime model resolved independently of the batch model
- **WHEN** the engine opens a realtime transcription session
- **THEN** it resolves the realtime model from an explicit realtime model setting (falling back to the batch model only when none is set), uses that model for the realtime endpoint even if it is not valid on the multipart `/audio/transcriptions` endpoint, and surfaces the resolved realtime model in diagnostics rather than silently changing models

#### Scenario: Audio frame appended
- **WHEN** normalized microphone frames are available during recording
- **THEN** the engine converts them to the realtime provider audio format and appends them to the active realtime input buffer in order without requiring the microphone callback to perform provider I/O

#### Scenario: Turn detection configured for streaming
- **WHEN** an optimized realtime session is opened
- **THEN** the engine configures provider turn detection appropriate to the realtime model so transcript deltas stream during capture — server-side voice activity detection for transcribe models that only transcribe on commit (segmenting speech at pauses), or manual-commit continuous streaming for realtime models that stream without segmentation — while the caller still controls the final commit after the required 1.2-second tail

#### Scenario: Trailing buffer committed on release
- **WHEN** the capture runtime finishes the required 1.2-second final tail
- **THEN** the engine commits the active realtime input buffer once to flush the trailing segment and waits for the matching completed transcript event, in addition to any provider-driven segment commits that occurred during capture

#### Scenario: Segment item observed
- **WHEN** the provider streams events for a turn segment
- **THEN** the engine establishes that segment's item identifier from the first event of the segment that carries one (a buffer-committed acknowledgement or the first transcript delta) and associates subsequent delta/completed events with that segment item

#### Scenario: Realtime event ordering across segments
- **WHEN** realtime delta and completed events arrive from the provider across one or more segments
- **THEN** the engine associates each event with its segment, drops stale or out-of-order events without retracting a newer transcript, and emits per-segment completed transcripts for the caller to accumulate into the session result
