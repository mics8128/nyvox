## Why

Nyvox is now a desktop dictation app rather than a macOS-only prototype, but the macOS path still lacks the system integration expected from a background voice input tool: a reliable settings entrypoint after the window is closed, launch-at-login control, complete hotkey setup, and clear proof that AutoInsert is using a non-clipboard primary path.

This change makes macOS feel like a resident utility: it starts and stays available predictably, prioritizes direct text insertion, and falls back to clipboard-based recovery only when insertion cannot complete safely.

## What Changes

- Add a macOS menu bar status item that remains available while the settings window is hidden.
- Add menu actions for Open Settings, checked Start at Login, checked Pause Listening, and Quit.
- Add a launch-at-login setting backed by the platform autostart mechanism.
- Keep close-window behavior as hide-to-background; Quit remains the explicit termination path.
- Complete macOS hotkey setup so onboarding and settings can capture, validate, save, reset, and re-register ordinary macOS activation chords.
- Keep macOS and Windows hotkey capture/activation backends separated by platform module; common settings/onboarding code consumes strategy/results instead of mixing platform checks.
- Harden macOS AutoInsert so the primary path is direct CGEvent Unicode insertion, with clipboard use only for explicit clipboard output or recovery fallback.
- Add insertion-path diagnostics that distinguish direct insertion, clipboard-only output, and user-initiated pasteboard fallback without storing transcript or clipboard payloads.
- Move readiness, permission, insertion recovery, and diagnostics routing behind coarse platform modules instead of fine-grained call-site platform branches.
- Add macOS compatibility verification for common target apps and record known limitations.
- Do not add an ordinary output-mode toggle: the product behavior is AutoInsert first, then preserved-text clipboard/retry recovery on failure.

## Capabilities

### New Capabilities
- `macos-desktop-integration`: macOS menu bar presence, background lifecycle, pause/resume, launch-at-login, and settings-window restoration behavior.

### Modified Capabilities
- `voice-input-settings-shell`: add macOS system integration controls and make onboarding hotkey setup editable rather than display-only.
- `configurable-hotkey-bindings`: require macOS-supported hotkey capture and validation for ordinary activation chords.
- `system-text-insertion`: clarify macOS AutoInsert primary/fallback behavior and require path diagnostics for direct vs clipboard-mediated insertion.
- `voice-input-settings-diagnostics`: expose macOS system integration state and insertion-path diagnostics without sensitive payloads.

## Impact

- Tauri shell: tray/menu bar setup, window restoration, pause/resume state, autostart plugin wiring, command surface for launch-at-login and listening state.
- macOS platform adapter: direct CGEvent insertion verification, fallback classification, insertion diagnostics, and compatibility evidence.
- UI settings/onboarding: hotkey setup in onboarding, system integration settings, menu bar state visibility, and no user-facing output-mode toggle.
- Specs and docs: update platform messaging from macOS-only to cross-platform with macOS as the primary release target; document macOS insertion behavior and manual verification results.
- Dependencies: likely Tauri `tray-icon` feature and `tauri-plugin-autostart` for launch-at-login.
