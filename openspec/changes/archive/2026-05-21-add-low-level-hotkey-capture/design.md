## Context

Nyvox currently stores a hotkey string and registers it through `tauri-plugin-global-shortcut`. That path is adequate for normal accelerator chords, but it cannot represent all keys a voice-input user may want, such as F13-F24, media keys, and vetted right-side modifier activation.

The capture runtime already has a useful abstraction seam: hotkey delivery is reduced to `Pressed` and `Released` commands sent to the capture worker. This change should keep that seam and replace only the platform-specific detection layer.

AutoHotkey is a useful model because it separates user-facing key names from lower-level key identity and can use a keyboard hook for hotkeys that the ordinary registration path cannot support. Nyvox should copy that shape, not embed AutoHotkey itself.

## Goals / Non-Goals

**Goals:**
- Make hotkey handling an explicit platform abstraction with independent Windows and macOS backends.
- Support a richer binding model on Windows for vetted special activation keys that the standard shortcut backend cannot represent.
- Keep the core capture/session logic backend-agnostic by delivering normalized press/release activation events.
- Add settings UI for recording and validating a binding without requiring users to hand-write low-level key syntax.
- Keep ordinary shortcuts on the existing global shortcut path when that path is sufficient.

**Non-Goals:**
- Replacing AutoHotkey or adding a scripting language.
- Implementing text expansion, hotstrings, remapping, macro playback, or app-specific automation.
- Guaranteeing access to hardware/firmware-handled keys that never reach Windows user-mode hooks.
- Changing macOS hotkey behavior beyond the shared abstraction and compatible settings model.
- Full remapping or macro behavior. Low-level Windows voice activation may suppress configured activation keys so they do not leak into the foreground app, but Nyvox will not rewrite those keys into other input.

## Decisions

1. Define a shared `HotkeyBinding` model and platform backend interface.

   Core/settings will store a stable normalized binding, display label, activation mode, and backend preference. Platform crates decide how to install the binding. The capture worker only receives `ActivationPressed` and `ActivationReleased`; it does not know whether the source was Tauri global shortcut, a Windows hook, or a future macOS backend.

   Alternative considered: keep the hotkey as a plain string parsed directly by Tauri. That preserves less code, but it makes special-key support impossible without leaking platform-specific syntax through the app.

2. Use a tiered Windows backend.

   Windows keeps ordinary chords on the standard shortcut backend and uses `WH_KEYBOARD_LL` only for allowlisted special bindings such as single-key `RControl`, `RAlt`, `AppsKey`, `F13`-`F24`, media/volume keys, and `CapsLock+key` prefix combinations. This keeps common shortcuts on the OS-supported path while still giving voice activation access to keys the shortcut API cannot reliably represent. Non-Windows platforms keep the normal global shortcut backend until they get their own low-level backend proposal.

   Alternative considered: always use the low-level hook on Windows. That maximizes capability but increases risk, increases suppression blast radius, and was less reliable while the settings WebView had focus.

3. Use AutoHotkey-inspired names, not full AutoHotkey syntax.

   Nyvox will accept ordinary shortcut chords and a practical low-level subset: named keys such as `F13`, `Media_Play_Pause`, `AppsKey`, `CapsLock+key`, and side-specific allowlisted modifiers such as `RControl` and `RAlt`. The settings capture UI is the primary input path; the UI presents a read-only candidate instead of asking users to type low-level syntax.

   Alternative considered: full AutoHotkey-compatible parser. That is too broad for this product because AutoHotkey syntax also implies script actions, hotstrings, context expressions, and hook forcing prefixes that Nyvox does not need.

4. Keep OS-specific semantics out of macOS.

   The shared binding model may store a platform-qualified binding. Windows-specific tokens are invalid on macOS unless mapped by a macOS backend. macOS can keep its existing shortcut mechanism until there is a separate proposal for lower-level macOS event taps.

   Alternative considered: one universal key grammar for all platforms. That sounds simpler but hides real OS differences and would create false compatibility promises.

5. Record diagnostics without raw key history.

   Diagnostics report backend kind, registration status, normalized binding, failure category, and remediation. They do not store arbitrary key history or a stream of user keystrokes. The settings capture flow records only the candidate binding being configured.

## Risks / Trade-offs

- Low-level keyboard hooks can be blocked by integrity level, security tooling, desktop boundaries, or WebView focus behavior -> Report the backend as unavailable when needed, use WebView capture for focused settings capture, and fall back to a safe registrable default when possible.
- Some special keys are handled by keyboard firmware or drivers before Windows user-mode hooks can see them -> Capture UI reports "not observed" and docs list the key as unsupported on that hardware.
- Custom combinations and arbitrary scan-code bindings can conflict with normal typing -> Do not expose them in the current UI; reject unsupported low-level candidates instead of storing them.
- Suppressing bare modifier keys changes their native foreground-app behavior while Nyvox is running -> Keep this scoped to explicitly configured allowlisted low-level bindings and make reset-to-default easy.
- Synthetic input from Nyvox text insertion could retrigger activation -> Ignore injected events when the Windows hook marks events as injected.
- Side-specific modifier behavior can differ by layout/keyboard -> Store both a display name and low-level identity, and prefer capture-generated bindings over hand-written strings.

## Migration Plan

1. Introduce the shared binding data model while migrating the existing string hotkey to a normal chord binding.
2. Add platform backend interfaces and keep the current Tauri global shortcut backend as the default implementation.
3. Add the Windows low-level backend behind the same interface and route only bindings that require it.
4. Add settings capture/validation UI and diagnostics.
5. Verify push-to-talk and toggle with simple chords, allowlisted special keys, and fallback failure cases.

Rollback is to keep the stored binding but force backend selection to the existing global shortcut backend and default chord when low-level registration fails.

## Open Questions

- Should scan-code-only bindings return later behind an advanced mode, or stay out of product scope?
