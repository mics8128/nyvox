## Why

When the realtime WebSocket fails *inside* the recognition worker (a dropped connection, a protocol error, or a failed commit), the worker emits a terminal failure and the HUD shows the red recovery card — even though the full utterance is still sitting in the local audio buffer and could be recognized over the batch HTTP path. The worst case (the socket dying at the moment the user releases the key) fails every time. The capture pipeline already buffers the complete audio and already has a batch fallback for sender-side backpressure; this change closes the gap so an in-worker transport failure recovers the same way instead of losing the user's words.

## What Changes

- Classify realtime worker failures into **recoverable transport failures** (WebSocket disconnect, protocol error, append/commit failure — the batch path can still produce text) versus **terminal failures** (missing configuration/credential — the batch path cannot help).
- On a recoverable transport failure, the realtime worker SHALL signal degradation back to the capture worker instead of emitting a terminal HUD failure, so the existing batch recognition path runs against the already-buffered audio segment.
- Guarantee exactly one terminal outcome per session via the existing `recognition_gen` guard, so the realtime worker and the batch fallback never both write a terminal HUD state.
- Reserve the failure recovery card for genuine total failure — when the batch fallback also fails, or the failure was non-recoverable. A recoverable fallback presents quietly (the HUD stays in the recognizing state and then succeeds).
- Soften the existing downgrade messaging so it fits the slimmed text-first HUD (no verbose "non-optimized path" sentence; at most a faint "重新辨識中…" hint).

## Capabilities

### New Capabilities
<!-- None: this hardens existing realtime + batch recognition behavior. -->

### Modified Capabilities
- `streaming-voice-input-performance`: add a requirement that an in-worker realtime transport failure falls back to batch recognition using the preserved local buffer, with a single coordinated terminal result.
- `voice-input-ui`: add a requirement that recoverable recognition failures recover silently (HUD remains in the recognizing state), with the failure recovery card reserved for total failure.

## Impact

- `src-tauri/src/capture.rs` — realtime worker no longer calls `emit_failure` for recoverable transport errors; new control signal back to `Worker`; `finish_recording`/degradation path drives the batch fallback with the buffered segment; softened `dispatch_downgraded`.
- No changes to the OpenAI engine, the batch (`transcribe_stream_required`) or realtime session APIs, or the session-event payload shape.
- Complements `slim-hud-text-preview` (the quiet recognizing presentation assumes the slimmed HUD) but does not depend on it for correctness.
