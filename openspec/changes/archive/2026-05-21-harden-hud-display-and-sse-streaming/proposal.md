## Why

Two real-world breakages surfaced after the model/endpoint redesign shipped: (1) the SSE batch path always failed with `StreamingFailed` even though the transcript was visible — OpenAI's `/v1/audio/transcriptions` SSE sends only `data:` lines with the event type inside the JSON (`"type"`), but the parser routed deltas/done off `event:` lines that never arrive, so nothing was parsed and every stream "completed" with empty text (hit directly in 穩定優先, and as the realtime→batch fallback in 即時優先). (2) The HUD did not appear where the user was working: it stuck to the primary monitor (it positioned on its own current monitor) and vanished when another app was full-screen on macOS. There was also no cue for when dictation starts or stops listening.

## What Changes

- **SSE parses the event type from the JSON payload** when the stream omits `event:` lines (OpenAI's transcription SSE), so partial deltas and the completed transcript are actually read; `event:` lines remain supported.
- **SSE failure falls back to the plain batch path** so a streaming hiccup yields a clean single transcript instead of a hard `StreamingFailed`.
- **HUD appears on the display under the cursor** (the active screen) rather than the monitor it was created on.
- **HUD floats over other apps' full-screen Spaces** (macOS) by joining all workspaces and staying on top.
- **Start/stop audio cue**: a short tick when capture starts and a pop when it stops listening, so the user knows the listening state without watching the HUD.

## Capabilities

### New Capabilities
<!-- None: this hardens existing capabilities. -->

### Modified Capabilities
- `speech-recognition-engine`: the SSE streaming path parses the event type from the `data:` JSON when no `event:` line is present, so data-only OpenAI streams emit deltas and a final transcript.
- `streaming-voice-input-performance`: a failed SSE streaming attempt falls back to the plain batch path to preserve the transcription.
- `voice-input-hud-window`: the HUD is shown on the active (cursor) display and remains visible over full-screen Spaces, and a session start/stop audio cue is emitted.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs` — `flush_event` derives the event type via `sse_event_type` from the JSON payload when `event:` lines are absent; regression test for the data-only shape.
- `src-tauri/src/capture.rs` — `run_recognition` recovers a `StreamingFailed` SSE attempt over `transcribe_batch`.
- `src-tauri/src/lib.rs` — `position_hud` targets the monitor under the cursor; HUD set visible-on-all-workspaces + always-on-top at setup; `dispatch_session_event` plays start/stop cues on real state transitions (macOS `afplay`).
