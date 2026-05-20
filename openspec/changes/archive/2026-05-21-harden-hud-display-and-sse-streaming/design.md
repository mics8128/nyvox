## Context

Post-redesign field bugs, fixed directly on the `improve-hud-multiscreen-and-feedback` branch and captured here for the spec record. Verified against live OpenAI: the transcription SSE has zero `event:` lines and carries `{"type":"transcript.text.delta"|"transcript.text.done", ...}` per `data:` line.

## Goals / Non-Goals

**Goals:** make SSE actually work against OpenAI; never surface a hard failure when a transcript exists; show the HUD where the user is looking and over full-screen apps; give a lightweight listening-state cue.

**Non-Goals:** Windows audio cue (macOS-only for now); native `NSWindowCollectionBehaviorFullScreenAuxiliary` (the Tauri all-workspaces API is the first cut); changing the realtime path's own finalize.

## Decisions

- **Route SSE on the JSON `type` when `event:` is absent.** Keep `event:`-line support for compatibility; derive type from the payload otherwise. Text already extracted from `delta`/`text` fields, so only routing was wrong.
- **SSE→batch safety net in the runtime, not the engine.** `run_recognition` retries a `StreamingFailed` stream over `transcribe_batch` (one clean result); keeps the engine's stream path strict while the caller stays resilient.
- **Position on the cursor's monitor.** `monitor_under_cursor` (cursor ∈ monitor bounds) with fallbacks to the window's current/primary monitor — fixes both the macOS wrong-screen and Windows primary-only behavior with one cross-platform change.
- **All-workspaces + always-on-top** for full-screen visibility via the Tauri window API; escalate to native collectionBehavior only if a full-screen app still hides it.
- **Native `afplay` cue, triggered from Rust** on `state-transition` events — the HUD never gets focus, so a webview/WebAudio cue would be suppressed; gated to transitions so audio-level/partial events don't retrigger.

## Risks / Trade-offs

- All-workspaces may not cover every full-screen app → fall back to native collectionBehavior. [mitigated: documented next step]
- `afplay` per cue spawns a process → run on a detached thread that waits, so no zombie. [mitigated]
- SSE→batch fallback adds one extra request when SSE fails → acceptable for a rare recovery path.
