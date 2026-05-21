# speech-recognition-engine Specification

## Purpose
Defines replaceable speech recognition engine contracts and the OpenAI-compatible backend used by Nyvox.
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
The system SHALL encode canonical PCM audio into provider upload payloads through a replaceable upload audio encoder. On the batch and SSE paths the system SHALL prefer a compressed Ogg/Opus payload when the configured endpoint supports it, and SHALL fall back to the WAV encoder otherwise. For custom or proxy endpoints hosting a known catalog model, endpoint resolution SHALL probe Ogg/Opus upload support before selecting the encoder; rejected or failed codec probes SHALL persist WAV as the selected encoder. Any compressed codec SHALL be linked into the application so that the end user does not install any additional software. The realtime path is unaffected and continues to send raw PCM16.

#### Scenario: Opus preferred when supported
- **WHEN** the OpenAI-compatible batch or SSE path prepares a canonical 16 kHz mono segment for upload and the configured endpoint is known or proven to accept Opus
- **THEN** the backend produces a 16 kHz mono Ogg/Opus multipart payload at a speech-tuned bitrate, with content type, filename, duration, encoded size, and codec/container metadata

#### Scenario: WAV used as default and fallback
- **WHEN** the endpoint's Opus support is unknown or unproven, or Opus encoding fails for an upload
- **THEN** the backend uses the WAV encoder to produce a 16 kHz mono PCM WAV multipart payload with content type, filename, duration, encoded size, and codec/container metadata

#### Scenario: Encoder unsupported by provider
- **WHEN** the selected upload encoder is not supported by the configured endpoint or fails provider capability probing
- **THEN** the engine refuses that encoder or falls back to the verified WAV encoder and surfaces the downgrade in diagnostics

#### Scenario: Custom endpoint upload codec is resolved
- **GIVEN** the configured endpoint is a custom or proxy endpoint
- **AND** the selected model is a known catalog model whose default provider supports Ogg/Opus uploads
- **WHEN** endpoint resolution runs after the endpoint/model is configured
- **THEN** the system probes whether that endpoint accepts an Ogg/Opus upload
- **AND** persists `ogg-opus` as the selected upload encoder only when the probe succeeds
- **AND** persists `wav-pcm16` when the probe is rejected or fails

#### Scenario: Compressed codec needs no end-user install
- **WHEN** the application ships with the compressed (Opus) encoder
- **THEN** the codec is vendored and statically linked into the application, so using compressed uploads requires no separately installed runtime library on the end user's machine

#### Scenario: Realtime path stays PCM16
- **WHEN** audio is sent on the realtime path
- **THEN** it remains raw 16-bit PCM per the realtime contract, and compression applies only to file-based uploads

#### Scenario: Selected codec recorded in diagnostics
- **WHEN** an upload payload is encoded for a session
- **THEN** diagnostics record the selected encoder/codec and the encoded size without persisting raw audio, transcript text, API keys, or target application text

### Requirement: Streaming partial transcript path
The system SHALL provide streaming recognition paths that emit partial transcript deltas and SHALL distinguish verified realtime or SSE streaming behavior from batch fallback. For SSE, the engine SHALL determine each event's type from the `event:` line when present and otherwise from the `data:` JSON payload's `type` field, since some OpenAI-compatible endpoints (including OpenAI's transcription endpoint) send only `data:` lines.

#### Scenario: Streaming supported by provider
- **WHEN** the configured backend and model support server-sent streaming and partial-transcript display is enabled
- **THEN** the engine emits partial transcript events to the session as deltas arrive, plus a final completed event when the stream ends

#### Scenario: Data-only SSE without event lines
- **WHEN** the provider streams transcription as `data:` lines whose JSON carries the event type (`transcript.text.delta` / `transcript.text.done`) and sends no `event:` lines
- **THEN** the engine routes deltas and the completed transcript off the JSON `type`, accumulating partials and a non-empty final transcript rather than completing with empty text

#### Scenario: Realtime transcription supported by provider
- **WHEN** the configured backend and model support realtime transcription and optimized streaming is enabled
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

### Requirement: Provider capability classification
The system SHALL classify each configured OpenAI-compatible endpoint/model by supported paths (batch, SSE, realtime), recording for realtime the session shape that actually streams (`continuous` or `server-vad`) and whether a batch fallback path exists, before allowing it in production recognition. Realtime SHALL be classified as supported only when a probe observes transcript deltas streaming during audio, not merely a session that opens.

#### Scenario: Capability resolved for a known model
- **WHEN** the configured model id matches the built-in catalog
- **THEN** the engine uses the catalog's supported paths, realtime session shape, and batch-fallback flag without sending probe traffic

#### Scenario: Realtime classified on real streaming
- **WHEN** the behavioral probe streams a short paused clip and observes transcript delta events arriving during the clip under a candidate session shape
- **THEN** the engine classifies the endpoint as realtime-capable and records the streaming session shape

#### Scenario: Session opens but does not stream
- **WHEN** a realtime WebSocket session opens and is accepted but produces no transcript deltas during the streamed probe clip
- **THEN** the engine does NOT classify the endpoint as realtime and records the higher-mode failure as a warning

#### Scenario: Multipart SSE requires real streaming events
- **WHEN** the configured endpoint accepts `/audio/transcriptions` with `stream=true` but returns a single non-streaming JSON body instead of `text/event-stream` delta events
- **THEN** the engine classifies the model as no-SSE and does not present it as streaming-capable

#### Scenario: Realtime-only model records no batch fallback
- **WHEN** the batch probe returns 404 for the configured model while the realtime probe streams deltas
- **THEN** the engine records batch and SSE as unsupported, realtime supported with its session shape, and has-batch-fallback as false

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

#### Scenario: Streaming failure after partials
- **WHEN** the SSE streaming path fails after partial deltas have been delivered and the streaming retry budget is exhausted
- **THEN** the engine fails the optimized streaming request with a stable streaming error, preserves any partial transcript already delivered, and does not silently convert the session into a successful optimized batch result

### Requirement: Realtime transcription audio contract
The system SHALL define a realtime transcription engine contract that supports opening a session with an explicit session shape, appending audio frames during capture, receiving transcript deltas across one or more turn segments, committing the input buffer to flush the trailing segment, and closing the session. The contract SHALL accept a primary realtime model and, separately, a batch-fallback model used only for recovery, instead of forcing a single model to serve both roles.

#### Scenario: Realtime session opened with a shape
- **WHEN** an optimized voice input session starts recording with a realtime-capable profile
- **THEN** the engine opens a realtime transcription session using the saved endpoint, the primary realtime model, language, credential, and the profile's recorded session shape, and reports connection readiness or a stable failure

#### Scenario: Realtime endpoint derived
- **WHEN** the engine opens a realtime transcription session
- **THEN** it derives the realtime endpoint separately from the multipart transcription URL and records sanitized endpoint metadata for diagnostics

#### Scenario: Distinct realtime and fallback models
- **WHEN** the profile's primary model is realtime-only (no batch path)
- **THEN** the engine uses the primary model for the realtime session and a separately configured batch-fallback model for any batch recovery, surfacing both in diagnostics rather than silently reusing one model for both roles

#### Scenario: Session shape applied from profile
- **WHEN** an optimized realtime session is opened
- **THEN** the engine opens it using the session shape recorded in the profile (`continuous` manual-commit for continuous-streaming models, `server-vad` for VAD-segmenting models) rather than trying all shapes every session, while the caller still controls the final commit after the required tail

#### Scenario: Audio frame appended
- **WHEN** normalized microphone frames are available during recording
- **THEN** the engine converts them to the realtime provider audio format and appends them to the active realtime input buffer in order without requiring the microphone callback to perform provider I/O

#### Scenario: Trailing buffer committed on release
- **WHEN** the capture runtime finishes the required final tail
- **THEN** the engine commits the active realtime input buffer once to flush the trailing segment and waits for the matching completed transcript event, in addition to any provider-driven segment commits that occurred during capture

#### Scenario: Segment item observed
- **WHEN** the provider streams events for a turn segment
- **THEN** the engine establishes that segment's item identifier from the first event of the segment that carries one and associates subsequent delta/completed events with that segment item

#### Scenario: Realtime event ordering across segments
- **WHEN** realtime delta and completed events arrive from the provider across one or more segments
- **THEN** the engine associates each event with its segment, drops stale or out-of-order events without retracting a newer transcript, and emits per-segment completed transcripts for the caller to accumulate into the session result

### Requirement: Low-volume uploads are level-normalized
The system SHALL peak-normalize the uploaded audio file toward a target level when the captured take is quiet, applying a bounded gain so it neither clips nor amplifies an essentially silent buffer, so that low input volume still transcribes well over the batch path.

#### Scenario: Quiet take is lifted before upload
- **WHEN** a captured segment's peak is below the upload target level and above the silence floor
- **THEN** the encoded upload audio is amplified toward the target by a capped gain without clipping

#### Scenario: Loud or silent take is left unchanged
- **WHEN** a captured segment is already at or above the target level, or is essentially silent
- **THEN** the upload audio is left unchanged

### Requirement: Active-title context prompt delivery
The speech recognition engine SHALL accept an optional active-title context prompt fragment for a recognition request and SHALL send it only when active-title sharing is enabled and the provider path supports prompt fields. Batch and SSE multipart transcription SHALL include the combined recognition prompt and title context in the multipart `prompt` field. Realtime `server-vad` transcription SHALL include the combined prompt in the realtime transcription prompt field. Realtime `continuous`, `ManualCommit`, and `ManualCommitLowDelay` SHALL NOT include active-title context prompt fields and SHALL report a prompt-unsupported delivery result.

#### Scenario: Batch request includes title context
- **WHEN** active-title sharing is enabled and a batch transcription request has a saved recognition prompt and an active-title context prompt fragment
- **THEN** the engine sends both through the provider prompt field without changing the audio payload or model selection

#### Scenario: SSE request includes title context
- **WHEN** active-title sharing is enabled and an SSE transcription request has an active-title context prompt fragment
- **THEN** the engine sends the title context through the same multipart prompt field used by batch transcription while preserving `stream=true`

#### Scenario: Realtime server-vad includes title context
- **WHEN** active-title sharing is enabled and a realtime session is opened with the `server-vad` session shape and an active-title context prompt fragment is available
- **THEN** the engine sends the title context through the realtime transcription prompt field

#### Scenario: Active-title sharing disabled
- **WHEN** active-title sharing is disabled for a recognition request
- **THEN** the engine sends no active-title context prompt on any provider path, even if a title was captured locally

#### Scenario: Continuous realtime omits title context
- **WHEN** a realtime session is opened with `continuous`, `ManualCommit`, or `ManualCommitLowDelay` session shape
- **THEN** the engine omits the active-title context prompt field and records that context prompts are unsupported for that session shape

#### Scenario: gpt-realtime-whisper does not receive title context
- **WHEN** the active profile for `gpt-realtime-whisper` resolves to the continuous realtime shape
- **THEN** the engine does not send active-title context to the provider and reports `realtime-continuous-does-not-support-prompt` as the omission reason

### Requirement: Prompt composition preserves user intent
The speech recognition engine SHALL combine the saved recognition prompt and the active-title context prompt without adding task classification, app category inference, or writing instructions. The active-title fragment SHALL remain distinguishable in diagnostics from the saved recognition prompt.

#### Scenario: Saved prompt and title context combined
- **WHEN** active-title sharing is enabled and both a saved recognition prompt and active-title context are available on a prompt-compatible path
- **THEN** the provider prompt contains a neutral app-and-title context fragment (`App: <app>` / `Title: <title>`) followed by the saved recognition prompt, kept distinguishable

#### Scenario: No inferred instructions added
- **WHEN** the active title appears to identify a site, app, document, pull request, chat, issue, or code file
- **THEN** the engine does not add inferred instructions about tone, task, target app type, or output style

#### Scenario: Context prompt separate in diagnostics
- **WHEN** diagnostics are emitted for a recognition request
- **THEN** the saved recognition prompt and active-title context delivery status are distinguishable so the user can inspect what title context was sent or omitted

