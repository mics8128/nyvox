# speech-recognition-engine Specification

## Purpose
TBD - created by archiving change build-efficient-voice-input. Update Purpose after archive.
## Requirements
### Requirement: Replaceable speech recognition engine
The system SHALL define a speech recognition engine interface that accepts audio segments and returns structured transcript results.

#### Scenario: Engine receives audio segment
- **WHEN** a voice capture session submits an audio segment for recognition
- **THEN** the engine returns a result containing transcript text, language metadata, timing metadata, and finality state

#### Scenario: Engine implementation swapped
- **WHEN** a different engine implementation is configured behind the same interface
- **THEN** the capture and post-processing pipeline uses it without changing session lifecycle behavior

### Requirement: OpenAI-compatible endpoint backend
The system SHALL provide an OpenAI-compatible speech transcription backend as the primary speech recognition implementation.

#### Scenario: Endpoint configured
- **WHEN** the endpoint base URL, API key, and model are configured and the user submits valid audio
- **THEN** the backend sends the audio to the configured endpoint and returns the transcript response through the common engine interface

#### Scenario: Endpoint not configured
- **WHEN** the endpoint base URL, API key, or model is missing
- **THEN** the backend returns a configuration error with remediation metadata and does not start recognition

#### Scenario: Provider returns incompatible response
- **WHEN** the configured endpoint returns a response that cannot be mapped to the common transcript result
- **THEN** the backend returns a provider compatibility error with sanitized diagnostic metadata

### Requirement: Future local recognition extension point
The system SHALL preserve a recognition engine boundary that can support local recognition backends in the future without changing voice session behavior.

#### Scenario: Local backend added later
- **WHEN** a future local backend is implemented behind the recognition engine interface
- **THEN** the capture, post-processing, insertion, and diagnostics pipeline can use it without changing their public behavior

### Requirement: Recognition language preferences
The system SHALL accept language preferences for Traditional Chinese, English, and mixed-language recognition.

#### Scenario: Traditional Chinese preferred
- **WHEN** the recognition options specify Traditional Chinese preference
- **THEN** the engine biases recognition metadata toward Traditional Chinese output

#### Scenario: Mixed-language input
- **WHEN** the user speaks a mixture of Chinese and English terms
- **THEN** the engine preserves recognized language metadata for downstream post-processing

### Requirement: Recognition performance metrics
The system SHALL record recognition latency and model metadata for each recognition request.

#### Scenario: Recognition completes
- **WHEN** the engine returns a successful transcript
- **THEN** the result includes timing metrics for queue wait, inference, first-delta latency (for streaming paths), and total recognition duration

#### Scenario: Recognition fails
- **WHEN** the engine fails to process an audio segment
- **THEN** the result includes a stable error code and diagnostic metadata without raw audio content

### Requirement: Engine audio input contract
The system SHALL require recognition engines to accept 16 kHz mono signed 16-bit PCM audio segments as the canonical in-process audio format for the batch and SSE streaming paths.

#### Scenario: Canonical audio submitted
- **WHEN** the capture pipeline submits a 16 kHz mono int16 PCM segment
- **THEN** the engine accepts the segment without requiring the caller to choose a file container or transport encoding

#### Scenario: Unsupported audio submitted
- **WHEN** an engine receives audio in a format other than the canonical contract
- **THEN** the engine rejects the request with an audio format error and does not attempt recognition

### Requirement: Pluggable upload audio encoding
The system SHALL encode canonical PCM audio into provider upload payloads through a replaceable upload audio encoder, with WAV as the MVP default.

#### Scenario: Default WAV encoder used
- **WHEN** the OpenAI-compatible batch or SSE path prepares a canonical audio segment for upload in the MVP configuration
- **THEN** the backend uses the default upload encoder to produce a 16 kHz mono PCM WAV multipart payload with content type, filename, duration, encoded size, and codec/container metadata

#### Scenario: Future compressed encoder configured
- **WHEN** a future WebM/Opus, M4A/AAC, MP3, or provider-specific encoder is enabled after capability verification
- **THEN** the backend can use the smaller provider-supported payload without changing voice session lifecycle, capture, post-processing, or insertion behavior

#### Scenario: Encoder unsupported by provider
- **WHEN** the selected upload encoder is not supported by the configured endpoint or fails provider capability probing
- **THEN** the engine refuses that encoder or falls back to the verified WAV encoder and surfaces the downgrade in diagnostics

### Requirement: Streaming partial transcript path
The system SHALL provide a streaming recognition path that emits partial transcript deltas while the session is still in the recognizing state.

#### Scenario: Streaming supported by provider
- **WHEN** the configured backend and model support server-sent streaming and partial-transcript display is enabled
- **THEN** the engine emits partial transcript events to the session as deltas arrive, plus a final completed event when the stream ends

#### Scenario: Streaming not supported by provider
- **WHEN** the configured backend or model does not support streaming, or the user has disabled partial transcripts
- **THEN** the engine transparently uses the batch path and emits only a final transcript event

#### Scenario: Streaming fails mid-session
- **WHEN** a streaming recognition request fails after partial deltas have been emitted
- **THEN** the engine reports a stable streaming error code while preserving any partial transcript already delivered to the session

### Requirement: Provider capability classification
The system SHALL classify each configured OpenAI-compatible endpoint as `batch-only`, `batch+sse`, or `realtime` before allowing it to be used in production recognition.

#### Scenario: Capability probe succeeds
- **WHEN** the user saves a new endpoint configuration
- **THEN** the engine runs a capability smoke test and records the resulting classification, model list, and any compatibility warnings without persisting audio or secrets

#### Scenario: Streaming probe fails on a configured endpoint
- **WHEN** the capability probe shows the endpoint rejects `stream=true` or returns an incompatible event shape
- **THEN** the engine downgrades the endpoint to `batch-only` and surfaces the downgrade in diagnostics

### Requirement: Partial transcript event ordering
The system SHALL define ordering and stability guarantees for partial transcript events emitted from the streaming path so that downstream consumers can render them without flicker or duplication.

#### Scenario: Partial deltas ordered within a session
- **WHEN** the streaming path emits multiple partial transcript delta events for the same recognition request
- **THEN** each delta carries a monotonically increasing sequence number scoped to that request and identifies the request it belongs to

#### Scenario: Out-of-order delta dropped
- **WHEN** a delta arrives with a sequence number less than or equal to the most recent delivered delta for the same request
- **THEN** the engine drops the out-of-order delta and records a diagnostic event without surfacing the stale text to consumers

#### Scenario: Completed event closes the stream
- **WHEN** the streaming path emits a completed event
- **THEN** no further delta or completed events are emitted for that request and the completed event carries the final transcript regardless of which deltas were previously delivered

#### Scenario: Delta after completed
- **WHEN** an additional delta arrives after a completed event for the same request
- **THEN** the engine ignores the delta and records a diagnostic event without retracting the final transcript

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

#### Scenario: Streaming failure mid-delta retried as batch
- **WHEN** the SSE streaming path fails after partial deltas have been delivered and the streaming retry budget is exhausted
- **THEN** the engine falls back to a single batch transcription attempt on the same captured audio, preserves any partial transcript already delivered, and marks the result as recovered-via-batch in diagnostics

