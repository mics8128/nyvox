## Why

Starting a new recording while the previous segment is still recognizing currently invalidates the previous recognition result, so the earlier dictated text can be lost. Users expect each press/release cycle to produce its own segment: the previous segment should finish and insert, while the new press starts a fresh segment.

## What Changes

- Allow a new recording session to take over HUD/live-preview ownership without cancelling older in-flight recognition.
- Keep explicit cancellation as the only action that discards pending recognition results.
- Ensure stale recognition partials and terminal HUD states do not overwrite the newer session's HUD, while final text from the older segment is still delivered.
- Ignore stale realtime fallback commands that can no longer safely use the current capture buffer.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `voice-recognition-runtime`: Preserve final delivery for older recognition attempts when a new session starts.

## Impact

- Affected runtime: capture/recognition generation handling in the Tauri capture worker.
- Affected specs: recognition cancellation/overlap behavior.
- No API, provider protocol, settings, or UI contract changes.
