## Why

The current Windows hotkey path uses Tauri/global-shortcut chord registration, which is good for ordinary shortcuts but too high-level for vetted special keys such as right-side modifiers, media keys, and F13-F24. Now that Windows text insertion is working through a lower-level native path, hotkey activation should get a limited lower-level path for practical speech keys without replacing the reliable shortcut backend.

## What Changes

- Add a Windows low-level keyboard capture backend for voice activation, using raw key events only for allowlisted special bindings where the existing global shortcut API cannot represent the requested binding.
- Add a configurable hotkey representation that can store normal chords, named special keys, right-side modifiers, function keys, media keys, and application keys.
- Add a capture/validation flow in settings so users can press a key or key combination and Nyvox records a normalized binding string plus diagnostics about whether it will use the normal shortcut API or the low-level hook backend.
- Preserve push-to-talk and toggle semantics: press/release events from either backend must feed the existing capture worker abstraction.
- Add safety rules for low-level hotkeys: avoid triggering while Nyvox settings inputs are focused, avoid recursive activation from Nyvox-generated synthetic input, preserve final text on failures, and fail closed if the hook cannot be installed.
- Keep macOS behavior unchanged except for accepting the shared binding model where applicable; Windows-only low-level hook behavior must be target-gated.

## Capabilities

### New Capabilities
- `configurable-hotkey-bindings`: User-configurable activation bindings, binding parsing/capture, supported key names, special keys, and validation behavior.

### Modified Capabilities
- `voice-capture-runtime`: Hotkey delivery can come from either global shortcut registration or a low-level backend while preserving the existing press/release capture contract.
- `voice-input-settings-diagnostics`: Settings and diagnostics expose capture, validation, backend choice, and remediation for configurable/special-key hotkeys.
- `windows-platform-runtime`: Windows reports low-level hotkey backend readiness and failure reasons separately from microphone and text insertion readiness.

## Impact

- `src-tauri` hotkey registration and global shortcut handler.
- `src-tauri/src/capture.rs` press/release command seam.
- `crates/nyvox-core` settings schema, defaults, validation, and persisted configuration migration.
- Windows platform code for `WH_KEYBOARD_LL` or equivalent low-level key event observation.
- Settings UI for hotkey capture, special key display, conflict/fallback messages, and diagnostics.
- Manual verification notes for supported special keys such as F13-F24, media keys, AppsKey, and right-side modifiers.
