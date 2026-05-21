## 1. Platform Dependencies And State

- [x] 1.1 Add Tauri tray/menu bar support and autostart plugin wiring for macOS without breaking Windows or unsupported-platform builds.
- [x] 1.2 Add persisted settings and backend commands for launch-at-login state and listening pause/resume state.
- [x] 1.3 Ensure startup visibility distinguishes first-run/incomplete onboarding, direct user launch, and launch-at-login background startup.

## 2. macOS Menu Bar Lifecycle

- [x] 2.1 Create the macOS menu bar status item with only Open Settings, checked Start at Login, checked Pause Listening, and Quit actions.
- [x] 2.2 Wire Open Settings to restore and focus the existing settings window with current settings and diagnostics.
- [x] 2.3 Wire Quit to unregister hotkeys, close warm realtime resources, hide HUD, and exit explicitly.
- [x] 2.4 Keep close-window behavior as hide-to-background, hide the Dock icon while only the menu bar item remains, and verify hotkey/HUD still work while settings is hidden.

## 3. Launch At Login

- [x] 3.1 Implement enable, disable, and read-current-state commands through the platform autostart backend.
- [x] 3.2 Add user-facing settings UI for Launch at Login and backend failure/remediation states.
- [ ] 3.3 Verify enabled launch starts hidden with menu-bar-only/Dock-hidden presence after onboarding is complete and shows settings when onboarding is incomplete. (Deferred by user; code implemented in lib.rs setup via AUTOSTART_ARG + onboarding_complete.)

## 4. Listening Pause And Resume

- [x] 4.1 Gate new hotkey activations when listening is paused while preserving the configured binding.
- [x] 4.2 Reflect pause/resume state consistently in the menu bar and settings/diagnostics.
- [x] 4.3 Define and implement active-session behavior when Pause is selected during recording or recognition.
- [x] 4.4 Keep Pause Listening runtime-only so the checked state resets after process restart.

## 5. macOS Hotkey Setup

- [x] 5.1 Add editable hotkey capture/validation/save/reset controls to the onboarding hotkey step.
- [x] 5.2 Harden macOS ordinary chord capture in settings and onboarding, including unsupported-key and timeout remediation.
- [x] 5.3 Re-register the hotkey after save/reset and verify diagnostics report configured binding, active binding, backend, and fallback state.
- [x] 5.4 Keep macOS and Windows hotkey capture/activation backends in separate platform modules with common code consuming only strategy/results.
- [x] 5.5 Verify representative macOS chords in dev and bundled builds.

## 6. AutoInsert-First macOS Insertion

- [x] 6.1 Keep user-facing Output settings fixed to AutoInsert-first behavior; do not add an ordinary output-mode toggle.
- [x] 6.2 Add insertion-path diagnostics for direct CGEvent Unicode insertion, explicit copy recovery, and pasteboard retry fallback.
- [x] 6.3 Ensure successful macOS AutoInsert does not read, write, snapshot, restore, or otherwise mutate the clipboard.
- [x] 6.4 Ensure direct insertion failures preserve final text and route through HUD copy/retry recovery.

## 7. Documentation And Verification

- [x] 7.1 Update README/ARCHITECTURE/ROADMAP/docs wording so Nyvox is not described as macOS-only, while macOS remains the primary release target for this change.
- [x] 7.2 Document macOS insertion paths: direct CGEvent primary, clipboard-only internal/recovery behavior, and pasteboard retry save/restore.
- [x] 7.3 Keep platform readiness, permission, insertion recovery, and diagnostics routing behind platform modules rather than mixed call-site platform checks.
- [x] 7.4 Record manual macOS compatibility results for Safari, Notes, Slack or another Electron chat app, VS Code, and Terminal.
- [x] 7.5 Validate with `cargo test --workspace`, `pnpm --dir ui build`, and `openspec validate --all --strict`.
