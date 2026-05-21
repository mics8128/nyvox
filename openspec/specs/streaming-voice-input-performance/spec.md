# streaming-voice-input-performance Specification

## Purpose
Defines realtime streaming readiness, fallback behavior, preview timing, and pause-aware transcript accumulation for optimized dictation.

## Requirements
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
- **THEN** the system continues appending the required 0.35-second tail audio, commits the trailing realtime input buffer, waits for the final segment's completed transcript, and finalizes the accumulated transcript of all turn segments exactly once

#### Scenario: Batch response to streaming request
- **WHEN** a provider accepts a recognition request with streaming requested but returns a plain batch JSON response instead of streaming events
- **THEN** the system treats the optimized streaming check as failed and records a provider compatibility warning without presenting the request as a streaming success

### Requirement: Final tail duration is fixed but configurable in architecture
The system SHALL use a fixed 0.35-second final capture tail in the MVP while keeping the duration represented through a single named runtime configuration seam for future user configurability.

#### Scenario: MVP tail duration applied
- **WHEN** an optimized session receives a normal stop or finalization signal
- **THEN** the runtime uses the fixed 0.35-second final tail from the named runtime configuration seam

#### Scenario: Future settings support added
- **WHEN** a later change exposes final tail duration as a user-editable setting
- **THEN** it can validate and persist that duration through the existing runtime seam without changing the capture lifecycle, realtime commit flow, or diagnostics stage names

### Requirement: End-to-end latency diagnostics
The system SHALL record privacy-preserving stage timing metrics for optimized voice input sessions without storing raw audio, API keys, target application text, or transcript bodies.

#### Scenario: Optimized session succeeds
- **WHEN** a streaming voice input session completes and text is inserted or copied
- **THEN** diagnostics include realtime connection latency, first-audio-append latency, first-delta latency, tail-capture duration, commit-to-final latency, post-processing latency, insertion latency, and total stop-signal-to-output latency

#### Scenario: Optimized session fails
- **WHEN** a streaming voice input session fails before output
- **THEN** diagnostics include the last completed stage, stable error code, elapsed stage timings available so far, and no transcript body or raw audio

### Requirement: Smoothness latency budgets
The system SHALL define measurable latency budgets for the optimized realtime voice input path and SHALL report budget misses in diagnostics.

#### Scenario: Healthy realtime session
- **WHEN** the optimized realtime path runs on a healthy machine and network
- **THEN** the system targets audio callback enqueue p95 under 1 ms, first-audio-append queued within 50 ms of capture, realtime-ready within 300 ms when warm or 1200 ms cold, first visible partial within 700 ms after speech reaches the provider, commit-to-final within 800 ms after the required tail, and insertion/HUD success dispatch within 150 ms after final post-processing

#### Scenario: Latency budget missed
- **WHEN** any smoothness budget is exceeded
- **THEN** diagnostics record the missed stage and duration without raw audio, transcript text, API key, clipboard payload, or target application text

### Requirement: Non-blocking audio fan-out
The system SHALL keep microphone capture independent from realtime network, provider parsing, and UI rendering work.

#### Scenario: Audio frame captured
- **WHEN** a microphone frame arrives during an optimized session
- **THEN** the audio callback performs only bounded local work and does not wait for provider I/O, HUD rendering, insertion, or diagnostics persistence

#### Scenario: Realtime sender backpressure
- **WHEN** the realtime sender cannot append frames within the configured queue and latency budget
- **THEN** the system records a backpressure diagnostic, preserves the local captured buffer for explicit recovery or fallback, and fails or downgrades the optimized session with a stable status instead of blocking microphone capture

#### Scenario: Streaming resampler used
- **WHEN** microphone input sample rate or channel count differs from the realtime provider input format
- **THEN** the system converts device audio directly to the realtime provider format with a stateful streaming resampler and records privacy-safe resampling cost metrics

### Requirement: Partial transcript rendering is coalesced
The system SHALL render realtime partial transcript updates at a bounded cadence so the HUD feels stable while still showing live progress.

#### Scenario: Provider emits frequent deltas
- **WHEN** the provider emits transcript deltas faster than the HUD update budget
- **THEN** the runtime coalesces deltas and renders the latest stable partial text at no more than the configured maximum cadence

#### Scenario: Final transcript arrives
- **WHEN** the completed transcript event arrives
- **THEN** the final text replaces any partial text and is treated as authoritative for post-processing and insertion

### Requirement: Optional realtime warm path
The system SHALL support a bounded warm path for verified realtime configurations to reduce first-utterance latency without sending audio before the user starts recording. When realtime is the active path and the prerequisites hold (verified configuration, credential present, remote disclosure acknowledged), the system SHALL keep the realtime path warm proactively and SHALL NOT incur any provider token or usage cost while the warm session is idle.

#### Scenario: Configuration verified
- **WHEN** the saved configuration has passed realtime verification and warming is enabled
- **THEN** the system may pre-warm or keep alive realtime connection resources for a bounded idle window without appending microphone audio

#### Scenario: Warm path expires or settings change
- **WHEN** the idle window expires, settings or credential changes, the app suspends, network fails, or the user disables warming
- **THEN** the system closes warmed realtime resources and records only privacy-safe status metadata

#### Scenario: Cold connection during short utterance
- **WHEN** recording begins before the realtime connection is ready
- **THEN** the system stores early audio in a bounded local buffer and appends it in order once the realtime session becomes ready

#### Scenario: Proactive warming when realtime is the active path
- **WHEN** realtime is the active recognition path and the prerequisites hold (verified config, credential present, disclosure acknowledged)
- **THEN** the system warms a realtime session in the background ahead of the next utterance — at app start, after a warm-signature-affecting settings/credential change, and after a warm session has been consumed — so the next first utterance is usually warm

#### Scenario: Warm session refreshed before limits
- **WHEN** a warm realtime session approaches its idle window or the provider session-duration limit
- **THEN** the system refreshes (re-warms) the session so a warm session stays available, closing the prior one

#### Scenario: Warm path is cost-free while idle
- **WHEN** a realtime session is warm and idle (connected, session configured, no microphone audio appended)
- **THEN** the system appends and commits no audio and creates no response, so no provider tokens or usage are billed while warm — only the free idle connection is held

#### Scenario: Warming stops when realtime is no longer the active path
- **WHEN** the active recognition path is no longer realtime, or the user revokes the remote disclosure
- **THEN** the system closes and clears any warm realtime session rather than holding an unused connection

### Requirement: Opt-in live streaming smoke test
The system SHALL provide an explicit live smoke test that uses the already saved Nyvox recognition settings and stored API key to validate real API streaming behavior.

#### Scenario: User runs saved-configuration streaming smoke test
- **WHEN** the user explicitly starts the streaming smoke test from diagnostics or a documented developer command
- **THEN** the system loads the persisted endpoint, model, language profile, realtime model mapping, and platform-stored API key used by production recognition, opens the realtime streaming path, appends a short in-memory probe in multiple chunks, commits it, and reports whether a committed item plus matching transcript events and final result were observed

#### Scenario: Saved credential missing
- **WHEN** the streaming smoke test is started but no API key is available in the platform credential store
- **THEN** the test fails with a credential-missing result and does not prompt for or log a plaintext API key

#### Scenario: Default test suite runs
- **WHEN** unit tests, UI tests, CI checks, or local default validation commands are run without the explicit live-smoke flag or command
- **THEN** the system MUST NOT send audio to a real recognition API or consume user quota

#### Scenario: Live smoke test completes
- **WHEN** the live streaming smoke test completes or fails
- **THEN** the result records provider classification, realtime endpoint host, transcript model, realtime model mapping, event counts, committed-item matching status, first-delta/final timing, usage duration when provided, stable status, and sanitized endpoint host without persisting raw audio, API keys, or transcript text

### Requirement: Realtime transport failure falls back to batch recognition
The system SHALL recover from a realtime recognition transport failure by recognizing the already-buffered audio over the batch path whenever a batch path is available and the failure is recoverable. When the primary model has no batch path, the system SHALL use the configured batch-fallback model for recovery; when no batch fallback is available at all, the system SHALL report a stable terminal failure that preserves any final/partial text rather than failing silently. The system SHALL produce exactly one terminal recognition outcome per session.

#### Scenario: WebSocket fails mid-recording with a batch path
- **WHEN** the realtime stream disconnects, returns a protocol error, or fails to append audio while the user is still recording, and a batch path (same model or the configured fallback model) is available
- **THEN** the realtime worker marks the session degraded without emitting a terminal failure, capture keeps buffering, and on finalization the buffered segment is recognized over the batch path

#### Scenario: Realtime-only model uses the fallback model
- **WHEN** a recoverable realtime failure occurs for a realtime-only primary model (no batch path)
- **THEN** the system recognizes the buffered audio over the batch path using the configured batch-fallback model

#### Scenario: No batch fallback available
- **WHEN** a recoverable realtime failure occurs, the primary model has no batch path, and no batch-fallback model is configured
- **THEN** the system reports a stable terminal failure that preserves the last partial transcript for copy/retry instead of discarding it

#### Scenario: Single terminal outcome
- **WHEN** a recoverable realtime failure has triggered the batch fallback for a session generation
- **THEN** the realtime worker does not emit a terminal transcript or failure for that generation, and only the batch path may complete it

#### Scenario: Non-recoverable failure is not retried
- **WHEN** the failure is missing configuration, a missing credential, or a realtime-model resolution error
- **THEN** the system does not attempt a batch fallback and reports the stable terminal failure directly

#### Scenario: Batch fallback also fails
- **WHEN** the batch fallback recognition itself fails after a recoverable realtime failure
- **THEN** the system reports a stable terminal failure and preserves the last partial transcript when one is available

#### Scenario: Commit-to-final wait is bounded
- **WHEN** the realtime input buffer has been committed at finalization and no terminal transcript arrives within the commit-to-final deadline
- **THEN** the system stops waiting and recovers over the batch path (or the configured fallback model) instead of blocking on the long per-read socket timeout

#### Scenario: Completion before commit acknowledgement still finalizes
- **WHEN** during finalization the provider emits a completed transcript for the current segment before, or instead of, a buffer-committed acknowledgement
- **THEN** the system treats that completed transcript as the final result rather than waiting indefinitely for a commit acknowledgement that may not arrive

### Requirement: Recognition path selected from persisted capability
The system SHALL select the recognition path for a session from the persisted endpoint profile and the user's path preference, rather than attempting the realtime path on every session. When more than one path is proven, the user preference decides (default batch+SSE); when only one path is proven, it is used. The realtime path SHALL be opened with the profile's recorded session shape. The runtime WebSocket→batch fallback still applies to unexpected mid-session failures.

#### Scenario: Realtime preferred and proven
- **WHEN** a session starts, the profile proves realtime for the current endpoint and model, and the user's preference is realtime (or realtime is the only proven path)
- **THEN** the system opens the realtime streaming path using the profile's recorded session shape

#### Scenario: Robust path preferred or only batch proven
- **WHEN** a session starts and either the user prefers the robust path or the profile proves only batch+SSE / batch-only
- **THEN** the system recognizes over the batch (or batch+SSE) path and does not open a realtime WebSocket connection

#### Scenario: Default preference is the robust path
- **WHEN** the profile proves both batch+SSE and realtime and the user has expressed no preference
- **THEN** the system defaults to the batch+SSE path

#### Scenario: Unknown or stale profile uses the robust batch path
- **WHEN** a session starts and no fresh profile exists for the current endpoint and model
- **THEN** the system uses the robust batch path for that session rather than forcing the fragile realtime path, and capability is re-resolved on the next connect rather than inline at session start

### Requirement: Live preview availability follows detected capability
The system SHALL make live partial-transcript preview availability follow the detected capability rather than a separate user preference.

#### Scenario: Realtime path shows live preview
- **WHEN** a session runs on the realtime path
- **THEN** the HUD shows cumulative live partial-transcript preview while the user is still speaking as recognition streams turn segments, not only at finalization

#### Scenario: Batch path shows no live-while-speaking preview
- **WHEN** a session runs on the batch path
- **THEN** the HUD shows a waiting/recognizing state without implying live-while-speaking partial text, and there is no user setting that claims to enable live preview on a non-streaming provider

### Requirement: Capture onset latency is minimized
The system SHALL begin microphone capture before performing per-session setup work (settings load, session/buffer construction, recognition-path selection) so device-startup latency overlaps that work and less audio is lost at the start of an utterance. The system SHALL also pre-cache input-device readiness so press-time capture does not pay device enumeration/negotiation cost, without holding the microphone open while idle.

#### Scenario: Setup overlaps device warmup
- **WHEN** a capture session starts
- **THEN** the microphone stream is opened first and frames captured during device warmup are retained for the session rather than dropped while per-session setup runs

#### Scenario: Device readiness pre-cached
- **WHEN** the application has started (and on input-device changes)
- **THEN** the system resolves and caches the input device and stream configuration so a hotkey press only builds and starts the stream, without enumerating devices or renegotiating configuration at press time

#### Scenario: Microphone not held open while idle
- **WHEN** no capture session is active
- **THEN** the microphone stream is not opened or held, so the OS microphone indicator stays off and no audio is captured while idle

#### Scenario: Cached device became unavailable
- **WHEN** the cached input device is no longer available at press time
- **THEN** the system falls back to live device enumeration for that session and refreshes the cache, rather than failing to capture

### Requirement: SSE streaming failure falls back to batch recognition
When a session runs over the SSE streaming path and that stream fails (for example a streaming/parse failure or a stream that cannot complete), the system SHALL recognize the buffered audio over the plain batch path before surfacing a failure, so a streaming hiccup yields a clean single transcript instead of a hard error. The system SHALL still produce exactly one terminal recognition outcome per session.

#### Scenario: SSE failure recovers over batch
- **WHEN** the SSE streaming attempt for a session returns a streaming failure while the buffered audio is still available
- **THEN** the system recognizes that audio over the plain batch path and uses its result as the session outcome

#### Scenario: Batch recovery also fails
- **WHEN** the plain batch recovery after an SSE failure itself fails
- **THEN** the system reports a stable terminal failure and preserves any partial transcript already shown

### Requirement: Recognition reuses a warm HTTP client
The system SHALL reuse a shared HTTP client across recognition sessions so the connection pool, DNS cache, and TLS sessions to the recognition host stay warm between utterances, rather than constructing a fresh client per recognition. Per-request timeouts SHALL preserve the configured recognition timeout.

#### Scenario: Second utterance reuses the warm client
- **WHEN** a recognition runs after a previous recognition to the same host
- **THEN** it reuses the shared HTTP client (warm connection pool / DNS / TLS) instead of building a new client and paying a fresh handshake

#### Scenario: Per-request timeout preserved
- **WHEN** a recognition request is issued through the shared client
- **THEN** the configured recognition timeout is applied per request, so moving the timeout off the client does not change effective request timeout behavior

#### Scenario: Client sharing is privacy-neutral
- **WHEN** the shared client is used across sessions
- **THEN** no API key, transcript body, target application text, or raw audio is cached or logged as a result of sharing the client

### Requirement: Pause-spacing diagnostics are privacy-preserving
The system SHALL record privacy-preserving metadata for realtime pause-aware segment joins when diagnostics are emitted. Diagnostics SHALL identify timing and decision categories without storing raw audio, transcript bodies, API keys, clipboard payloads, or target application text.

#### Scenario: Long pause spacing recorded
- **WHEN** the runtime joins realtime turn segments and inserts a space because the pause reached the configured threshold
- **THEN** diagnostics record the pause duration or bucket and the `inserted_space` decision without recording either segment's transcript text

#### Scenario: Short pause join recorded
- **WHEN** the runtime joins realtime turn segments using the existing character-aware join because the pause is below the configured threshold
- **THEN** diagnostics may record the pause duration or bucket and the `existing_join` decision without recording either segment's transcript text

#### Scenario: Diagnostics omitted
- **WHEN** no diagnostics sink or field is available for a session
- **THEN** pause-aware spacing still applies to the transcript output and the absence of pause-spacing diagnostics does not change user-facing behavior
