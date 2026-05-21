## Why

Realtime dictation behavior is getting harder to debug from the UI because important runtime decisions are only visible through transient HUD state or internal counters. Nyvox needs a privacy-preserving local diagnostics surface, but it must not become telemetry or normal-user output.

## What Changes

- Add a developer-mode-only local session diagnostics timeline for recent voice-session metadata.
- Record only privacy-safe metadata such as session event kind, HUD state, sanitized endpoint host, stable error/message codes, text presence, and dropped audio-level event count.
- Do not record audio, transcript content, API keys, full endpoint URLs, or target application text.
- Hide and clear the diagnostics timeline when developer mode is off.
- Leave remote telemetry out of scope.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `voice-input-settings-diagnostics`: Add developer-gated local session diagnostics and privacy constraints.

## Impact

- Affected backend: Tauri diagnostics DTO and session-event dispatch path.
- Affected UI: Diagnostics section shows the local session timeline only when developer mode exposes diagnostics.
- No remote service, file persistence, API credential, audio, or transcript storage changes.
