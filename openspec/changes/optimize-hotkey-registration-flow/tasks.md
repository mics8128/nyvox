## 1. Capture-time validation

- [x] 1.1 Add a `validate_hotkey_binding` Tauri command that runs `hotkey::parse_binding` + `hotkey_error_message` and returns `{ ok, normalized, label, error }` without registering or saving.
- [x] 1.2 Add the `validateHotkeyBinding` API wrapper and types in `ui/src/lib/api.ts` / `ui/src/lib/types.ts`.
- [x] 1.3 Call validation in the UI the instant capture completes; show the normalized label when valid and the localized reason when invalid, and gate the save control on validity.

## 2. Live capture feedback

- [x] 2.1 Render the in-progress chord live on the WebView capture path from the existing `seen`/`pressed` tracking (no new backend event).
- [x] 2.2 Change the native capture channel item to a typed update enum (`Progress` / `Done`) and emit `Progress` from the capture hook on each key transition.
- [x] 2.3 In `start_hotkey_capture`, translate `Progress` into a `hotkey-capture-progress` event and `Done` into the existing `hotkey-capture-result` event.
- [x] 2.4 Render the live preview from `hotkey-capture-progress` on the native path, degrading to current behavior if no progress events arrive.

## 3. Record-in-place hotkey field

- [x] 3.1 Replace the four-button capture card with a record-in-place binding field (click the field to start capture) with idle / recording / pending states.
- [x] 3.2 Show contextual save and discard for a pending candidate and keep a reset-to-default control available; remove redundant controls when no candidate is pending.
- [x] 3.3 Show the valid-binding rules (modifier and reserved-key constraints) before the user attempts capture.
- [x] 3.4 Verify onboarding presents the same record-in-place field, live preview, and rules (shared `InputSection`).

## 4. Low-level permission pre-check

- [x] 4.1 In the save path, when a candidate's backend preference is low-level on macOS, probe the existing Input Monitoring permission before registering.
- [x] 4.2 On missing permission, keep the prior binding and return a stable `hotkey-input-monitoring-missing` remediation mapped to a localized message; standard chords skip the probe.
- [x] 4.3 Surface the pre-check remediation code in diagnostics rather than a generic registration failure.

## 5. Remove dead capture command

- [x] 5.1 Remove the `capture_hotkey_binding` command and function from `src-tauri/src/lib.rs` (including the invoke handler entry).
- [x] 5.2 Remove the `captureHotkeyBinding` wrapper from `ui/src/lib/api.ts`.

## 6. Validation

- [x] 6.1 Run `cargo test --workspace` and fix any failures. (passed; `cargo clippy` also clean)
- [x] 6.2 Run `pnpm --dir ui build` and fix any type/build errors. (passed)
- [x] 6.3 Run `openspec validate --all --strict` and resolve any issues. (19 passed)
- [x] 6.4 Record that the native (Windows) progress path is implemented but unverified on this machine. (macOS dev box — Windows low-level capture/progress not runtime-verified)
