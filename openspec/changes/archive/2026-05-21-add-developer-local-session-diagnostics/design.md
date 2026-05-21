## Context

Nyvox already gates the Diagnostics section behind developer mode and exposes privacy-safe readiness/provider fields. Runtime session events and pause/realtime decisions remain hard to inspect after the HUD event has passed, and sending telemetry would be inappropriate for a dictation app.

## Goals / Non-Goals

**Goals:**

- Keep a bounded in-memory timeline of recent session-event metadata for local debugging.
- Collect and display the timeline only when developer mode is enabled.
- Ensure diagnostics remain privacy-safe: no audio, transcript text, API key, full endpoint URL, or target application text.

**Non-Goals:**

- No remote telemetry, analytics service, or automatic upload.
- No file persistence or exported diagnostics package.
- No user-facing diagnostics outside developer mode.

## Decisions

- Use an in-memory ring buffer managed by the Tauri backend. Alternative: write a local log file, but file retention needs explicit export/cleanup controls and is unnecessary for the first pass.
- Record sanitized session-event metadata at the existing `dispatch_session_event` seam. Alternative: instrument each capture path separately, but the dispatch seam covers HUD/runtime states consistently and avoids duplicating privacy filtering.
- Treat developer mode off as both a display gate and a collection gate. When disabled, the buffer is cleared and new events are ignored.

## Risks / Trade-offs

- [Risk] The timeline misses internal decisions that do not emit a session event. → Mitigation: start with the safest common seam; add dedicated privacy-filtered event types later if needed.
- [Risk] Developers may want historical logs after restarting the app. → Mitigation: keep this first pass memory-only; export/retention can be designed separately with explicit user control.
