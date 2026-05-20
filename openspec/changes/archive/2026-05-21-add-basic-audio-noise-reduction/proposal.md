## Why

Microphone input can carry low-level room noise and DC offset that reduce recognition quality, especially when the user is testing across Windows applications and expects insertion to feel immediate. Nyvox needs a small local cleanup step before audio leaves the capture pipeline, without adding provider-specific behavior or storing raw audio.

## What Changes

- Add a deterministic basic noise-reduction stage for captured PCM audio.
- Apply the same cleanup to buffered/batch capture and realtime append paths before recognition.
- Keep the cleanup lightweight: DC offset removal plus a soft noise gate that attenuates quiet floor noise without muting speech.
- Add unit coverage for offset removal, quiet-floor attenuation, and speech-scale preservation.

## Capabilities

### New Capabilities
- `audio-noise-reduction`: Local captured-audio cleanup before recognition.

### Modified Capabilities

## Impact

- Affected code: `crates/nyvox-core/src/audio.rs`, `src-tauri/src/capture.rs`.
- No settings schema, UI, API, or provider dependency changes.
- Recognition receives cleaned PCM in both realtime and buffered capture paths.
