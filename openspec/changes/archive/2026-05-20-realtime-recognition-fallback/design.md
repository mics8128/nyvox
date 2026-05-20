## Context

Recognition runs on two paths in `src-tauri/src/capture.rs`:

- **Realtime** (`run_realtime_recognition`): a worker thread streams resampled frames over a WebSocket session and emits partial/final transcripts.
- **Batch** (`run_recognition`): takes a complete `AudioSegment` and calls `engine.transcribe_stream_required` over HTTP SSE.

Critically, `Worker::on_frame` already pushes every canonical frame into `BoundedAudioBuffer` (retained up to `max_recording + pre_roll + post_roll`) *in parallel* with realtime streaming. So at `finish_recording` the complete utterance is always available as an `AudioSegment`, independent of WebSocket health.

A partial fallback already exists: when the `Worker → realtime worker` mpsc send fails (`TrySendError::Full`/`Disconnected`), `handle_realtime_send_error` sets `realtime_degraded` and drops the channel; `finish_recording` then runs `spawn_recognition` (batch) and `dispatch_downgraded` shows a `recognizing` HUD state.

The gap: WebSocket failures that surface *inside* the worker thread — `append_audio`/`poll_event`/`commit`/`next_event` returning `Err`, `next_event` returning `None` at commit, or a `RealtimeTranscriptEvent::Closed` — call `emit_failure(...)` directly and return. That paints `failed-with-text` even though the buffered audio could be recognized by the batch path. WS death at/after release is a guaranteed failure card.

## Goals / Non-Goals

**Goals:**
- An in-worker realtime transport failure recovers via the batch path using the buffered segment, instead of failing.
- Exactly one terminal HUD outcome per session (no realtime/batch double-write).
- Recoverable fallback is visually quiet (stay in `recognizing`); the recovery card is reserved for total failure.

**Non-Goals:**
- No reconnect/retry of the WebSocket itself (we fall straight to batch — simpler and the audio is already complete).
- No engine API changes; both recognition paths already exist.
- No new persistence of audio beyond the existing in-memory bounded buffer.

## Decisions

**1. Realtime worker reports recoverable failures back to the capture `Worker` instead of emitting a terminal HUD event.**
Add a control signal (e.g. a `CaptureCommand::RealtimeFailed { code }` delivered on the existing `control_tx`, or an equivalent shared flag) that the realtime worker sends on a recoverable transport error before returning, *without* calling `emit_failure`. The `Worker` records it like the existing `realtime_degraded` state and lets the normal finalize path run the batch fallback. Alternatives considered: having the realtime worker itself spawn the batch path (rejected — it doesn't own the audio buffer, and centralizing terminal decisions in `Worker` keeps `recognition_gen` coordination in one place).

**2. Classify failures at the point they occur.**
Recoverable: WebSocket disconnect/`Closed`, `RealtimeProtocolError`, append/commit/poll transport errors, `RealtimeUnavailable`, `RealtimeBackpressure`. Terminal (skip batch, fail directly): `ConfigurationMissing`, `CredentialMissing`, and realtime-model resolution errors — the batch path shares the same config/credential and would fail identically. Terminal failures keep today's `emit_failure` behavior.

**3. Timing-aware fallback.**
- Failure *during recording* (user still holding): mark degraded silently, keep buffering; the batch path runs at `finish_recording`. Live partials simply stop until the final result — acceptable.
- Failure *at/after release* (finalizing): the `Worker` is already in `recognizing`; run batch immediately with the buffered segment. HUD stays on the recognizing spinner, then resolves to success.

**4. Single terminal result via `recognition_gen`.**
The batch fallback is spawned with the same `gen`. The realtime worker, having chosen to defer, must not emit any terminal event for that `gen`. The existing `valid(&recognition_gen)` guards in `run_recognition` ensure a stale/cancelled session never writes the HUD.

**5. Quiet HUD presentation.**
On recoverable fallback, do not dispatch `failed-with-text`. Keep `recognizing`; soften `dispatch_downgraded` to at most a faint hint (drop the "已改用非 optimized 辨識路徑" sentence) consistent with the slimmed text-first HUD. Only when the batch fallback itself errors (or the failure was terminal) does `emit_failure` produce the recovery card, preserving the last partial text when available.

## Risks / Trade-offs

- [Double terminal write race: realtime worker fails at nearly the same instant the Worker finalizes] → All terminal writes are gated by `recognition_gen`; the worker defers (no emit) on recoverable failure, so only the batch path can complete that `gen`.
- [User-visible latency: batch re-recognition of the whole utterance after a late WS death] → Unavoidable given no live result arrived; still strictly better than failing. Diagnostics already capture stage timings; the fallback should record a stable degraded status.
- [Silent partial loss: partials shown before the WS died are discarded when batch produces authoritative final text] → Final text replaces partials by existing contract; if batch *also* fails, the recovery card preserves the last partial.
- [Spec overlap with `slim-hud-text-preview` on `voice-input-ui`] → Mitigated by expressing the quiet-recovery behavior as an ADDED requirement (new requirement block) rather than modifying the same "Voice input HUD lifecycle" requirement slim-hud edits, so the two changes archive independently.
