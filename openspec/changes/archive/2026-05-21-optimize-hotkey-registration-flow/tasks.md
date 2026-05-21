## 1. Capture-time validation

- [x] 1.1 Add a `validate_hotkey_binding` Tauri command that runs `hotkey::parse_binding` and returns `{ ok, normalized, label, error }` without registering or saving.
- [x] 1.2 Add the `validateHotkeyBinding` API wrapper and types in `ui/src/lib/api.ts` / `ui/src/lib/types.ts`.
- [x] 1.3 Call validation in the UI the instant capture completes; show the normalized label when valid and the localized reason when invalid, and gate save on validity.

## 2. Live capture feedback

- [x] 2.1 Render the in-progress chord live on the WebView capture path from the existing `seen`/`pressed` tracking.
- [x] 2.2 Change the native capture channel item to a typed `CaptureUpdate` (`Progress` / `Done`) and emit `Progress` from the Windows capture hook on each key transition.
- [x] 2.3 In `start_hotkey_capture`, translate `Progress` into a `hotkey-capture-progress` event and `Done` into `hotkey-capture-result`.
- [x] 2.4 Render the live preview from `hotkey-capture-progress` on the native path, degrading to current behavior if no progress events arrive.

## 3. Record-in-place hotkey field

- [x] 3.1 Replace the four-button capture card with a record-in-place binding field (idle / recording / pending / invalid states).
- [x] 3.2 Show contextual save and discard for a pending candidate; keep reset-to-default available; remove redundant controls.
- [x] 3.3 Show the platform-appropriate valid-binding rules before the user attempts capture.
- [x] 3.4 Verify onboarding presents the same record-in-place field, live preview, and rules (shared `InputSection`).

## 4. Hardened validation rules

- [x] 4.1 Reject single ordinary keys on the standard backend (e.g. `Space`, `Tab`, `F5`, arrows) with `reserved-hotkey-single-key`.
- [x] 4.2 Reject `Shift`+single-character chords (`reserved-hotkey-shift-character`); accept the same key with a non-Shift modifier.
- [x] 4.3 Reject `Esc` in any combination (not only as a single key).

## 5. macOS bare right-side modifier low-level

- [x] 5.1 Rewire the macOS CGEventTap to activate on bare right-side modifiers (right Command, right Option, right Control) via flagsChanged press/release; remove CapsLock support.
- [x] 5.2 Accept these bindings in validation on macOS (and stop treating right `Super`/Command as a Windows key on macOS); keep the Windows low-level set unchanged.
- [x] 5.3 Record bare right-side modifiers directly in the hotkey field (keep the Command side for a single modifier; normalize chords to the standard backend).

## 6. Terminology and dead code

- [x] 6.1 Unify user-facing wording (快捷鍵 / 錄製 / 組合鍵 / 修飾鍵; Cmd/Ctrl/Option) across settings, onboarding, and error messages.
- [x] 6.2 Remove the unused `capture_hotkey_binding` command, `captureHotkeyBinding` API, and the dead `capture_next_binding` platform helpers.

## 7. Validation

- [x] 7.1 Run `cargo test --workspace` (passed) and `cargo clippy` (clean).
- [x] 7.2 Run `pnpm --dir ui build` (passed).
- [x] 7.3 Run `openspec validate --all --strict` (passed).
- [ ] 7.4 Manually verify on macOS: standard chord, recording a single right Command/Option (push-to-talk), live preview, capture-time validation, reset. (Windows low-level/progress path unverified on this machine.)
