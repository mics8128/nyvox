## Why

Nyvox currently uses an energy-based voice activity gate to decide whether a capture contains speech. That baseline is simple and predictable, but it can be fooled by keyboard taps, bumps, and other loud non-speech sounds. The app should let developer-mode users compare WebRTC VAD against the current baseline without removing the existing cleanup stage or changing normal-user defaults.

The developer diagnostics screen has also grown into a long list of raw fields. It should be grouped into readable operational sections so the current capture, provider, hotkey, insertion, and session state can be inspected without placeholder-looking clutter.

## What Changes

- Add a persisted experimental VAD backend setting with `energy`, `webrtc-relaxed`, `webrtc-normal`, and `webrtc-aggressive`.
- Keep `energy` as the default and fallback for older settings files.
- Use the selected VAD backend for the final speech/no-speech gate that prevents silence/noise-only recordings from reaching recognition.
- Preserve the existing capture cleanup stage for DC offset removal, adaptive attenuation, AGC, and limiting.
- Surface the VAD backend in the developer capture settings and diagnostics.
- Reorganize the diagnostics screen into concise grouped summaries and a clearer recent-session event log.

## Capabilities

### New Capabilities

### Modified Capabilities
- `voice-input-settings-diagnostics`: persisted settings and developer diagnostics include the capture VAD backend.
- `voice-capture-runtime`: capture finalization uses the selected VAD backend for speech/no-speech gating.

## Impact

- Affected backend: `crates/nyvox-core/src/settings/mod.rs`, `crates/nyvox-core/src/vad.rs`, `src-tauri/src/capture.rs`, `src-tauri/src/lib.rs`.
- Affected frontend: `ui/src/settings/sections/InputSection.tsx`, `ui/src/settings/sections/DiagnosticsSection.tsx`, UI settings/diagnostics DTOs, i18n.
- New dependency: Rust `webrtc-vad` crate for the experimental WebRTC VAD backend.
