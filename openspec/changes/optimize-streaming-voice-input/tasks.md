## 1. Capture Tail Finalization

- [x] 1.1 Add a named 1.2-second final capture tail constant or internal setting seam in the core/session layer, keeping the MVP value fixed while preserving a path to future user configurability
- [x] 1.2 Update push-to-talk release handling so final recognition handoff waits for exactly 1.2 additional seconds of live microphone capture
- [x] 1.3 Update toggle stop handling so final recognition handoff waits for exactly 1.2 additional seconds of live microphone capture
- [x] 1.4 Ensure VAD finalization and hotkey stop precedence preserve the final tail without adding an unbounded silence wait
- [x] 1.5 Add core/session tests for push-to-talk, toggle, VAD precedence, cancellation during tail capture, and maximum-duration interaction

## 2. Streaming-Required Recognition Path

- [x] 2.1 Add a realtime transcription engine/session trait that can open, append ordered audio frames, commit, receive delta/final events, and close
- [x] 2.2 Implement realtime endpoint derivation separately from the existing multipart transcription URL builder
- [x] 2.3 Implement explicit realtime model setting or compatibility mapping and surface saved-model-to-realtime-model mapping in diagnostics
- [x] 2.4 Implement the OpenAI-compatible realtime transcription adapter using the saved endpoint/model/language/credential path and 24 kHz mono PCM input where required by the provider
- [x] 2.5 Configure manual commit / no automatic provider turn commit for optimized sessions so the 1.2-second tail is deterministic
- [x] 2.6 Add committed-item correlation so only matching realtime delta/completed events update the current turn
- [x] 2.7 Add a streaming-required mode/status to the recognition runtime so optimized sessions cannot silently present batch fallback as streaming success
- [x] 2.8 Tighten existing OpenAI-compatible SSE response validation to distinguish valid streaming events from batch-shaped JSON returned to `stream=true`
- [x] 2.9 Change streaming failure after partials to preserve partial text and surface a stable streaming failure for optimized sessions instead of silently claiming batch recovery success
- [x] 2.10 Keep any non-optimized or explicit fallback path clearly labeled as downgraded/batch-only in diagnostics and HUD state
- [x] 2.11 Add mocked realtime/SSE tests for append/commit, manual commit config, committed-item correlation, valid deltas/final, final-only streaming, batch-shaped response, streaming rejection, mid-stream failure, event ordering, backpressure, and rate-limit retry behavior

## 3. Realtime Capture Wiring

- [x] 3.1 Start the realtime transcription session when the voice session enters recording, before or alongside microphone stream startup
- [x] 3.2 Add a bounded early-audio buffer so short utterances captured before realtime readiness are appended in order once the session opens
- [x] 3.3 Replace unbounded audio ingress with bounded nonblocking enqueue or ring buffer and record callback enqueue p95, queue depth, and dropped/late frame diagnostics
- [x] 3.4 Add a stateful streaming resampler that converts device audio directly to realtime provider format without device-to-16k-to-24k double resampling
- [x] 3.5 Fan normalized/realtime-ready microphone frames to both the bounded capture buffer and realtime sender queue without blocking the audio callback
- [x] 3.6 Add a dedicated realtime sender worker with bounded queue, append-lag budget, backpressure diagnostics, and stable failure/downgrade behavior
- [x] 3.7 Continue appending audio during the required 1.2-second final tail, then commit the realtime input buffer exactly once
- [x] 3.8 Emit HUD partials from realtime delta events while recording and finalizing, guarded by the existing generation token and coalesced to a bounded cadence
- [x] 3.9 Fall back to the completed-segment SSE/batch path only when optimized streaming is explicitly unavailable, and label the session as non-optimized/downgraded
- [x] 3.10 Add tests for callback nonblocking behavior, stateful resampler chunk boundaries, cancellation/new-session while realtime connection, append, commit, backpressure, or final events are in flight

## 4. Saved-Config Live Streaming Smoke Test

- [x] 4.1 Add a backend command or documented developer command that loads `PersistentSettingsStore` plus the platform credential store used by production recognition
- [x] 4.2 Build the smoke engine config through the same `build_engine_config` path as production recognition and connection testing
- [x] 4.3 Generate a short non-user in-memory realtime-format PCM probe, append it through the realtime path in multiple chunks, and commit the buffer
- [x] 4.4 Require the smoke test to observe session open/update, append success, input-buffer commit acknowledgment, committed item id, and matching completed transcript event
- [x] 4.5 Return a stable smoke-test result containing sanitized endpoint host, realtime endpoint host, model, realtime model mapping, provider classification, event counts, item correlation status, first-delta/final timings, optional usage duration, and stable error category
- [x] 4.6 Keep the live smoke test bounded by fixed audio duration, fixed timeout, and no default retry so it cannot spend unbounded quota
- [x] 4.7 Ensure the live smoke test is opt-in only and cannot run from default unit tests, UI tests, CI checks, or automatic diagnostics refresh
- [x] 4.8 Add tests for missing credential, missing endpoint/model, provider incompatibility, timeout/network failure, item-id mismatch, final-only classification, and successful mocked realtime streaming

## 5. Latency Diagnostics and Hot-Path Optimization

- [x] 5.1 Add timestamp collection for session start, realtime connection ready, first audio append, first delta, stop signal, tail start/end, commit, committed-item observed, final event, post-processing complete, insertion complete, and HUD event emission
- [x] 5.2 Store only durations, event counts, queue health, callback enqueue p95, append queue depth max, dropped/late frames, resample cost per audio second, sanitized host/model, stable status, and error codes; do not store raw audio, API keys, clipboard payload, target text, or transcript bodies
- [x] 5.3 Add explicit smoothness budget checks for callback enqueue p95, realtime-ready, first-audio-append, first visible partial, commit-to-final, insertion handoff, and HUD update cadence
- [x] 5.4 Remove avoidable duplicate post-processing, unnecessary cloning, and extra thread/UI waits on the final transcript-to-insertion path
- [x] 5.5 Ensure cancellation/new-session generation checks still discard stale streaming deltas, final events, post-processing output, and insertion results
- [x] 5.6 Add diagnostics tests proving stage timings and budget misses are populated on success and partial failure without storing content

## 6. Realtime Warm Path

- [x] 6.1 Add an optional bounded realtime warm path for saved configurations that have passed realtime verification
- [x] 6.2 Ensure warming never appends microphone audio before recording and closes on idle timeout, settings/credential change, network error, app suspend, or user privacy toggle
- [x] 6.3 Reuse warm resources on recording start when available, otherwise use the bounded early-audio buffer during cold connection setup
- [x] 6.4 Add tests for warm reuse, idle expiry, settings invalidation, credential invalidation, and disabled warming

## 7. UI and Diagnostics Wiring

- [x] 7.1 Add diagnostics UI state for optimized realtime streaming readiness: verified, blocked, downgraded, failed, and not tested
- [x] 7.2 Add an explicit live streaming API test action in diagnostics/recognition setup that clearly indicates it will call the saved provider using the stored key
- [x] 7.3 Render smoke-test result details without transcript text: sanitized endpoint host, realtime endpoint host, model, realtime model mapping, streaming event counts, item correlation, first-delta/final timing, budget misses, and remediation hint
- [x] 7.4 Show distinct readiness classes for `verified_realtime`, `batch_sse_only`, `batch_only`, `failed`, and `not_tested`
- [x] 7.5 Update HUD behavior so realtime partials can appear during recording, tail-finalizing countdown is visible after stop, and batch-only/downgraded sessions do not imply live partials or optimized streaming status
- [x] 7.6 Coalesce HUD partial transcript updates to the configured cadence while immediately rendering terminal final/error states

## 8. Verification

- [x] 8.1 Run the Rust unit tests covering capture/session, OpenAI-compatible engine, realtime adapter, recognition runtime, and diagnostics
- [x] 8.2 Run UI typecheck/test coverage for diagnostics and HUD state rendering
- [x] 8.3 Run OpenSpec validation for `optimize-streaming-voice-input`
- [x] 8.4 Run the opt-in live streaming smoke test against the user's saved configuration and confirm it observes real realtime streaming behavior
- [x] 8.5 Manually verify one end-to-end dictation path: hotkey release, 1.2-second tail, recording-time partials, final post-processing, insertion/copy result, latency diagnostics, and no audio callback backpressure
