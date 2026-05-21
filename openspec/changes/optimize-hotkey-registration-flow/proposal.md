## Why

Capturing an activation hotkey gave no feedback while keys were held: the candidate only appeared after capture ended, the settings card spread the flow across four buttons, and reserved/unsupported reasons surfaced only after pressing save. The validation rules also let through chords that fire during normal use (single ordinary keys, `Shift`+letter), and the macOS low-level path only supported `CapsLock`+key — which macOS exposes as a toggle with no observable hold, so it leaked the letter and could not behave as a real chord. Meanwhile users who want a single right-side modifier (right Command / right Option) as a push-to-talk key had no working option on macOS.

## What Changes

- Show the in-progress chord live while capture is active (WebView and native paths), instead of revealing the candidate only after capture completes.
- Replace the multi-button capture card with a record-in-place binding field (click to record) and a reduced, contextual control set, with the valid-binding rules shown up front.
- Validate the captured candidate at capture time and show the reserved/unsupported reason before save.
- Harden validation: reject single ordinary keys (e.g. `Space`, `F5`), `Shift`+single-character (ordinary typing), and `Esc` in any combination.
- Replace macOS `CapsLock` low-level support with bare right-side modifier activation (right Command, right Option, right Control) via CGEventTap — real modifiers with reliable press/release. The binding field records a single right-side modifier directly (keeping the Command side), while multi-key chords normalize to the standard backend. `Super`/Command is no longer treated as a Windows key on macOS.
- Unify user-facing terminology (快捷鍵 / 錄製 / 組合鍵 / 修飾鍵 and the Cmd/Ctrl/Option naming) across settings, onboarding, and error messages.
- **BREAKING (internal command surface)**: remove the unused blocking `capture_hotkey_binding` Tauri command and its `captureHotkeyBinding` API wrapper, superseded by `start_hotkey_capture` plus the `hotkey-capture-result` event.

## Capabilities

### New Capabilities
<!-- None: this change refines existing capture/validation, platform low-level support, and settings behavior. -->

### Modified Capabilities
- `configurable-hotkey-bindings`: live in-progress feedback, capture-time validation, hardened unsafe-shortcut rules, and platform-scoped low-level activation (macOS bare right-side modifiers; Windows low-level set; no macOS CapsLock).
- `voice-input-settings-shell`: record-in-place hotkey field with reduced controls and visible rules that records macOS bare right-side modifiers directly, in both settings and onboarding.

## Impact

- Tauri shell (`src-tauri/src/hotkey.rs`, `src-tauri/src/lib.rs`): live capture progress events, capture-time validation command, hardened validation rules, macOS CGEventTap rewired for bare right-side modifiers (CapsLock removed), removal of the dead `capture_hotkey_binding` command, unified message wording.
- macOS/Windows platform capture (`src-tauri/src/hotkey.rs` platform modules): native progress on Windows; macOS event tap for bare right-side modifiers.
- UI (`ui/src/settings/sections/InputSection.tsx`, `ui/src/settings/OnboardingWizard.tsx`, `ui/src/lib/api.ts`, `ui/src/lib/types.ts`, `ui/src/settings/settings.css`): record-in-place field (records bare right-side modifiers directly), live preview, inline validation/rules, unified wording.
- No change to the stored binding format or to standard-shortcut backend selection.
