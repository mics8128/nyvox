## MODIFIED Requirements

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
