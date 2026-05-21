## Why

Capturing an activation hotkey today gives no feedback while keys are held: the candidate only appears after capture ends, the settings card spreads the flow across four buttons, and reserved/unsupported reasons surface only after the user presses save. On macOS, `CapsLock`-prefix bindings also fail late — only when low-level registration is attempted without Input Monitoring permission. The result is a capture flow that feels unresponsive and surprises users with errors after the fact, unlike comparable dictation apps where the field updates live and validates as you type the chord.

## What Changes

- Show the in-progress chord live while capture is active, on both the WebView capture path (macOS) and the native capture path (Windows), instead of revealing the candidate only after capture completes.
- Replace the multi-button capture card with a record-in-place binding field (click the field to start capturing) and a reduced, clearer control set.
- Surface the list of valid hotkey rules up front, and validate the captured candidate immediately when capture completes — showing the reserved/unsupported reason before save rather than after.
- Pre-check macOS Input Monitoring permission for low-level (`CapsLock`-prefix) candidates before attempting registration, with clear remediation when the permission is missing.
- **BREAKING (internal command surface)**: remove the unused blocking `capture_hotkey_binding` Tauri command and its `captureHotkeyBinding` API wrapper, now fully superseded by `start_hotkey_capture` plus the `hotkey-capture-result` event.

## Capabilities

### New Capabilities
<!-- None: this change refines existing capture/validation and settings behavior. -->

### Modified Capabilities
- `configurable-hotkey-bindings`: capture must emit live in-progress feedback and validate the captured candidate at capture time (not only at save).
- `voice-input-settings-shell`: hotkey setup becomes a record-in-place field with a reduced control set and visible capture rules, in both settings and onboarding.
- `voice-input-settings-diagnostics`: low-level (`CapsLock`-prefix) bindings must report an Input Monitoring permission pre-check result before registration is attempted.

## Impact

- Tauri shell (`src-tauri/src/hotkey.rs`, `src-tauri/src/lib.rs`): live capture progress events, capture-time validation command, low-level permission pre-check, removal of the dead `capture_hotkey_binding` command.
- macOS/Windows platform capture (`src-tauri/src/hotkey.rs` platform modules): emit in-progress key updates during capture.
- UI (`ui/src/settings/sections/InputSection.tsx`, `ui/src/settings/OnboardingWizard.tsx`, `ui/src/lib/api.ts`, `ui/src/lib/types.ts`, `ui/src/settings/settings.css`): record-in-place field, live preview, inline validation/rules, remove `captureHotkeyBinding`.
- No change to the stored binding format or to backend selection logic (standard-shortcut / low-level hook / CGEventTap).
