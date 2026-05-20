## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Low-volume uploads are level-normalized
The system SHALL peak-normalize the uploaded audio file toward a target level when the captured take is quiet, applying a bounded gain so it neither clips nor amplifies an essentially silent buffer, so that low input volume still transcribes well over the batch path.

#### Scenario: Quiet take is lifted before upload
- **WHEN** a captured segment's peak is below the upload target level and above the silence floor
- **THEN** the encoded upload audio is amplified toward the target by a capped gain without clipping

#### Scenario: Loud or silent take is left unchanged
- **WHEN** a captured segment is already at or above the target level, or is essentially silent
- **THEN** the upload audio is left unchanged
