## Context

Hotkey capture spans the Tauri backend (`src-tauri/src/hotkey.rs`, `src-tauri/src/lib.rs`) and the React settings UI (`ui/src/settings/sections/InputSection.tsx`, reused by `OnboardingWizard.tsx`). Two capture paths exist: macOS uses WebView key events (`capture_strategy() == "webview"`); Windows uses a native low-level keyboard hook that emits one final `hotkey-capture-result` event. Validation lives in Rust (`hotkey::parse_binding` → reserved/supported checks, mapped to messages by `hotkey_error_message`). Saving goes through `save_hotkey_binding`, which test-registers the candidate before persisting and restores the prior binding on failure.

Today the candidate only appears after capture finishes, the card exposes four buttons (capture / save / discard / reset), reserved/unsupported reasons only surface after pressing save, and macOS `CapsLock`-prefix bindings fail late because Input Monitoring is only exercised at registration time. A blocking `capture_hotkey_binding` command and its `captureHotkeyBinding` API wrapper remain registered but unused.

## Goals / Non-Goals

**Goals:**
- Live in-progress chord feedback during capture on both the WebView and native paths.
- A record-in-place binding field with a reduced, contextual control set and visible capture rules, shared by settings and onboarding.
- Validate the captured candidate at capture time (before save) using the existing Rust rules as the single source of truth.
- Pre-check macOS Input Monitoring for low-level (`CapsLock`-prefix) candidates before registration, with clear remediation.
- Remove the dead `capture_hotkey_binding` command and `captureHotkeyBinding` API.

**Non-Goals:**
- Changing the stored binding format or backend-selection logic (standard-shortcut / Windows low-level hook / macOS CGEventTap).
- Adding new low-level capabilities on non-macOS/Windows platforms.
- Reworking the activation runtime (push-to-talk / toggle) or the HUD.

## Decisions

1. **Unify the UI on a single "current chord" model.**
   The field renders one of: idle (saved binding label), recording (live in-progress chord), or pending (captured candidate + inline save/discard). The WebView path already tracks `seenRef`/`pressedRef`, so live preview there is a local render with no new backend event. The native path feeds the same model via a progress event.

   Alternative considered: separate components per state. Rejected — one model keeps settings and onboarding consistent and avoids button sprawl.

2. **Carry native capture progress over the existing channel as a typed update.**
   Change the native capture channel item from `Result<String, String>` to an enum (`CaptureUpdate::Progress(String)` / `CaptureUpdate::Done(Result<String, String>)`). The capture hook computes the current chord on each key transition and sends `Progress`; the waiting thread in `start_hotkey_capture` (which holds the `AppHandle`) translates `Progress` into a `hotkey-capture-progress` event and `Done` into the existing `hotkey-capture-result` event.

   Alternative considered: emit Tauri events directly from the hook thread. Rejected — the hook thread has no `AppHandle`; routing through the existing waiter keeps event emission in one place.

3. **Add a dedicated `validate_hotkey_binding` command for capture-time validation.**
   Returns `{ ok, normalized, label, error }` by running `hotkey::parse_binding` + `hotkey_error_message` without registering or saving. The UI calls it the instant capture completes and shows the normalized label (valid) or the localized reason (invalid), gating the save control on validity.

   Alternative considered: duplicate the reserved/supported rules in TypeScript. Rejected — the rules must stay single-sourced in Rust to avoid drift.

4. **Pre-check low-level permission inside the save path, surfaced via a stable remediation code.**
   In `register_hotkey_candidate` (and the onboarding save), when `binding.backend_preference == LowLevel` on macOS, probe the existing Input Monitoring permission before registering. If missing, return a stable remediation (`hotkey-input-monitoring-missing`) mapped to a localized message, keep the prior binding, and reflect the code in diagnostics. Standard chords skip the probe entirely.

   Alternative considered: always attempt registration and interpret the failure. Rejected — the pre-check gives a precise, actionable message instead of a generic "registration failed".

5. **Remove the dead capture command outright.**
   Delete `capture_hotkey_binding` from the invoke handler and its function, plus `captureHotkeyBinding` in `api.ts`. No migration needed because nothing calls it; `start_hotkey_capture` + `hotkey-capture-result` already covers capture.

## Risks / Trade-offs

- Native (Windows) progress path is unverifiable on this machine → keep the change minimal and behavior-preserving for the final result; only add progress emission alongside the existing final result, and gate UI rendering so the absence of progress events degrades to today's behavior.
- WebView `CapsLock` key transitions are toggle-like in browsers → live preview must render from the same `seen`/`pressed` tracking already used to finalize, not from a new heuristic, to avoid divergence between preview and saved candidate.
- Capture-time validation adds a round-trip per capture → it runs once on completion (not per keystroke), so latency is negligible.
- Record-in-place field changes a familiar layout → keep reset reachable and keep the saved binding visible so users are not surprised.

## Migration Plan

1. Add `validate_hotkey_binding`; wire capture-time validation in the UI.
2. Introduce the typed native capture update + `hotkey-capture-progress`; render live preview from local state (WebView) and progress events (native).
3. Replace the button cluster with the record-in-place field and contextual controls, in `InputSection` (and thereby onboarding).
4. Add the macOS low-level permission pre-check and remediation code; surface it in diagnostics.
5. Remove `capture_hotkey_binding` / `captureHotkeyBinding`.
6. Validate with `cargo test --workspace`, `pnpm --dir ui build`, and `openspec validate --all --strict`.

Rollback is to restore the previous `InputSection` layout and the removed command; the binding format and backends are untouched, so saved hotkeys remain valid either way.

## Open Questions

- Should the live preview also show a transient "release to confirm" hint during the post-release debounce window, or just the chord? (Leaning: show the chord only, to stay quiet.)
