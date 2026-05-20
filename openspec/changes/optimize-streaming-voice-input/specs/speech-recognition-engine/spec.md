## MODIFIED Requirements

### Requirement: Streaming partial transcript path
The system SHALL provide streaming recognition paths that emit partial transcript deltas and SHALL distinguish verified realtime or SSE streaming behavior from batch fallback.

#### Scenario: Streaming supported by provider
- **WHEN** the configured backend and model support server-sent streaming and partial-transcript display is enabled
- **THEN** the engine emits partial transcript events to the session as deltas arrive, plus a final completed event when the stream ends

#### Scenario: Realtime transcription supported by provider
- **WHEN** the configured backend and model support realtime transcription and optimized streaming is enabled
- **THEN** the engine accepts appended audio frames during capture, emits transcript deltas while audio is still being captured, and emits a final completed event after the caller commits the input buffer

#### Scenario: Streaming not supported by provider
- **WHEN** the configured backend or model does not support streaming, or the user has explicitly disabled the optimized streaming flow
- **THEN** the engine reports a streaming-unavailable or downgraded state before using any batch-only path and does not present the request as an optimized streaming session

#### Scenario: Streaming fails mid-session
- **WHEN** a streaming recognition request fails after partial deltas have been emitted
- **THEN** the engine reports a stable streaming error code while preserving any partial transcript already delivered to the session

#### Scenario: Streaming request returns batch-shaped response
- **WHEN** the backend requests streaming but the provider returns a non-streaming batch response shape
- **THEN** the engine records a provider compatibility failure for the optimized streaming path and does not count the request as streaming-capable

### Requirement: Provider capability classification
The system SHALL classify each configured OpenAI-compatible endpoint as `batch-only`, `batch+sse`, or `realtime` before allowing it to be used in production recognition.

#### Scenario: Capability probe succeeds
- **WHEN** the user saves a new endpoint configuration or explicitly runs the saved-configuration streaming smoke test
- **THEN** the engine runs a capability smoke test and records the resulting classification, model list when available, streaming event evidence, and any compatibility warnings without persisting audio or secrets

#### Scenario: Realtime probe succeeds
- **WHEN** the saved configuration accepts realtime audio append and commit events and returns transcript delta or completed events
- **THEN** the engine classifies the endpoint as `realtime` and makes it eligible for the optimized voice input flow

#### Scenario: Multipart SSE probe succeeds without realtime
- **WHEN** the saved configuration supports `/audio/transcriptions` with `stream=true` but does not pass realtime audio append and commit verification
- **THEN** the engine classifies the endpoint as `batch+sse` and does not make it eligible for the optimized voice input flow

#### Scenario: Streaming probe fails on a configured endpoint
- **WHEN** the capability probe shows the endpoint rejects `stream=true`, returns an incompatible event shape, or fails to emit a valid streaming completion signal
- **THEN** the engine downgrades the endpoint to `batch-only` for non-optimized use, blocks optimized streaming readiness, and surfaces the downgrade in diagnostics

### Requirement: Recognition retry and rate-limit policy
The system SHALL define a deterministic retry policy for recognition requests so that transient provider failures do not silently lose audio or repeatedly burn user quota.

#### Scenario: Transient server error retried
- **WHEN** the engine receives a 5xx response or a connection reset on a batch or SSE request that has not yet delivered a final transcript
- **THEN** the engine retries the request up to a bounded retry count with exponential backoff, surfaces the retry attempts in diagnostics, and fails with a stable error code if the retry budget is exhausted

#### Scenario: Rate limit response observed
- **WHEN** the engine receives a 429 response that includes a retry hint
- **THEN** the engine waits for the hinted delay before the next attempt, bounded by a configured maximum wait, and surfaces the rate-limit state to the UI so the user is not left wondering why recognition is paused

#### Scenario: Rate limit without retry hint
- **WHEN** the engine receives a 429 response without a retry hint
- **THEN** the engine applies the configured default rate-limit backoff for the next attempt and emits a diagnostic event with the sanitized response metadata

#### Scenario: Authentication or quota failure not retried
- **WHEN** the engine receives a 401, 403, or quota-exhausted response category
- **THEN** the engine does not retry, fails the session with a stable credential or quota error code, and surfaces remediation metadata to the UI

#### Scenario: Streaming failure after partials
- **WHEN** the SSE streaming path fails after partial deltas have been delivered and the streaming retry budget is exhausted
- **THEN** the engine fails the optimized streaming request with a stable streaming error, preserves any partial transcript already delivered, and does not silently convert the session into a successful optimized batch result

## ADDED Requirements

### Requirement: Realtime transcription audio contract
The system SHALL define a realtime transcription engine contract that supports opening a session, appending audio frames during capture, committing the input buffer, receiving transcript deltas, and closing the session.

#### Scenario: Realtime session opened
- **WHEN** an optimized voice input session starts recording with a realtime-capable provider
- **THEN** the engine opens a realtime transcription session using the saved endpoint/model/language/credential and reports connection readiness or a stable failure

#### Scenario: Realtime endpoint derived
- **WHEN** the engine opens a realtime transcription session
- **THEN** it derives the realtime endpoint separately from the multipart transcription URL and records sanitized endpoint metadata for diagnostics

#### Scenario: Realtime model compatibility resolved
- **WHEN** the saved transcription model is not directly accepted by the realtime provider
- **THEN** the engine uses only an explicit realtime model setting or compatibility mapping and surfaces that mapping in diagnostics rather than silently changing models

#### Scenario: Audio frame appended
- **WHEN** normalized microphone frames are available during recording
- **THEN** the engine converts them to the realtime provider audio format and appends them to the active realtime input buffer in order without requiring the microphone callback to perform provider I/O

#### Scenario: Manual turn boundary configured
- **WHEN** an optimized realtime session is opened
- **THEN** the engine disables provider automatic turn commits or uses provider-equivalent manual boundary configuration so the caller controls commit after the required 1.2-second tail

#### Scenario: Input buffer committed
- **WHEN** the capture runtime finishes the required 1.2-second final tail
- **THEN** the engine commits the active realtime input buffer exactly once and waits for the matching completed transcript event

#### Scenario: Committed item observed
- **WHEN** the provider acknowledges the committed input buffer with an item identifier
- **THEN** the engine records the identifier and accepts only transcript delta/completed events associated with that item for the current turn

#### Scenario: Realtime event ordering
- **WHEN** realtime delta and completed events arrive from the provider
- **THEN** the engine associates them with the active committed item/session and drops stale or out-of-order events without retracting a newer final transcript
