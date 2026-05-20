## 1. Binding Model And Migration

- [x] 1.1 Add a shared `HotkeyBinding` model that separates normalized binding, display label, backend preference, and platform-specific key identity.
- [x] 1.2 Migrate existing persisted `hotkey` strings to the new binding model without changing the effective default shortcut.
- [x] 1.3 Add parser/normalizer tests for ordinary chords, named special keys, left/right modifiers, `vkNN`, `scNNN`, and custom combinations.

## 2. Platform Hotkey Abstraction

- [x] 2.1 Define a platform hotkey backend interface that emits normalized activation pressed/released events.
- [x] 2.2 Adapt the current Tauri global shortcut path to the new backend interface.
- [x] 2.3 Keep capture/session state backend-agnostic by routing all backends through the existing capture worker press/release commands.
- [x] 2.4 Add fallback behavior when the configured binding cannot be registered by any backend.

## 3. Windows Low-Level Backend

- [x] 3.1 Implement the Windows low-level keyboard backend behind `cfg(target_os = "windows")`.
- [x] 3.2 Match configured bindings against key-down/key-up events using virtual-key, scan-code, extended-key, and side-specific modifier state.
- [x] 3.3 Ignore injected events so Nyvox text insertion cannot recursively trigger voice activation.
- [x] 3.4 Support push-to-talk release semantics for low-level bindings when the activation key is released.
- [x] 3.5 Report stable failure categories for hook install failure, key not observable, unsupported binding, conflict/fallback, and permission/integrity restrictions.

## 4. Settings UI And Diagnostics

- [x] 4.1 Add a hotkey capture UI that records a candidate binding, shows its normalized label, and saves only after user confirmation.
- [x] 4.2 Remove free-text hotkey entry and validate captured candidates before saving.
- [x] 4.3 Show active backend, fallback state, and remediation in diagnostics without storing arbitrary key history.
- [x] 4.4 Add reset-to-default behavior and verify it re-registers the platform backend.

## 5. Verification

- [x] 5.1 Verify ordinary shortcut behavior still works through the standard shortcut backend.
- [ ] 5.2 Verify Windows low-level bindings for supported F13-F24, media keys, AppsKey, and right-side modifiers; verify rejected reserved/unsupported candidates.
- [x] 5.3 Verify push-to-talk and toggle activation modes behave identically across the standard and low-level backends.
- [x] 5.4 Verify macOS builds are not linked to Windows hook code and existing macOS hotkey behavior is unchanged.
- [x] 5.5 Run `cargo test --workspace`, `pnpm --dir ui build`, and `openspec validate add-low-level-hotkey-capture --strict`.

## 6. Documentation And Archive Readiness

- [x] 6.1 Document supported binding syntax, Windows-only special-key behavior, and known hardware/firmware limitations.
- [ ] 6.2 Record manual Windows compatibility results for release-gating special key classes.
- [ ] 6.3 Archive only after validation passes and user-accepted Windows special-key behavior is recorded.
