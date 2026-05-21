## Context

Nyvox already keeps the settings window independent from the background listener: closing the main window hides it while the process, hotkey listener, and HUD remain available. That lifecycle needs a visible macOS background presence so users can reopen settings, pause dictation, and quit deliberately after the window is hidden.

The macOS insertion adapter already has two distinct paths: AutoInsert attempts direct CGEvent Unicode insertion, while clipboard writes are used for intentional clipboard output or user-initiated pasteboard retry. The product decision for this change is that normal users do not choose an output mode. Nyvox should attempt AutoInsert first, preserve recognized text on failure, and expose clipboard/retry recovery only after a failure or explicit recovery action.

Tauri v2 supports tray/menu bar icons through the `tray-icon` feature and `TrayIconBuilder`; its autostart plugin supports macOS launch-at-login via LaunchAgent. macOS direct insertion remains based on Quartz/CoreGraphics event posting. AXUIElement direct mutation and InputMethodKit are separate research tracks, not this change's implementation path.

## Goals / Non-Goals

**Goals:**
- Add a macOS menu bar status item as the stable background entrypoint.
- Add launch-at-login settings and backend state synchronization.
- Let users configure the activation hotkey in onboarding and settings on macOS.
- Keep user-facing output behavior fixed as AutoInsert-first with preserved-text fallback.
- Record which insertion path was attempted and used, without storing transcript or clipboard payloads.
- Verify direct CGEvent insertion across representative macOS apps and document failure modes.

**Non-Goals:**
- Add a general output-mode toggle.
- Replace CGEvent insertion with clipboard as the normal path.
- Implement a full macOS input method through InputMethodKit.
- Implement AXUIElement direct insertion as a committed production path.
- Change Windows behavior or complete Windows release-gate verification in this change.
- Add local/offline speech recognition, vocabulary management, or preview-first editing.

## Decisions

1. Use a Tauri menu bar/tray icon as the background control surface.

   The settings window can remain hidden without making Nyvox feel lost. When hidden, macOS should switch to menu-bar-only presence by hiding the Dock icon / using accessory-style activation; opening settings from the menu bar restores normal foreground window presence. The status item should stay minimal: Open Settings, checked Start at Login, checked Pause Listening, and Quit. Quit must be the only UI path that terminates the background listener.

   Alternative considered: rely on relaunching the app from Finder/Dock to reopen settings. That is too weak for a resident input utility and conflicts with the existing hide-on-close lifecycle.

2. Add launch-at-login through `tauri-plugin-autostart`.

   This keeps platform startup registration out of custom LaunchAgent file manipulation. Settings should read the actual autostart state, allow enable/disable, and recover gracefully if plugin calls fail.

   Alternative considered: write LaunchAgent plist files directly. That gives more control but increases migration and cleanup risk.

3. Keep AutoInsert-first as a product invariant.

   The app may retain internal `ClipboardOnly` semantics for fallback, tests, and explicit recovery operations, but the default product UI must not ask users to choose between AutoInsert and clipboard-only. If direct insertion fails, the HUD preserves text and offers copy/retry; any pasteboard-based retry is an explicit recovery path.

   Alternative considered: expose an Output mode segmented control. The user rejected this because it weakens the expected voice-input behavior.

4. Harden, classify, and verify the existing CGEvent Unicode path before researching deeper macOS insertion.

   CGEvent Unicode insertion is the current non-clipboard equivalent to Windows native Unicode input injection. The immediate work is to prove when it succeeds, surface when it fails, and stop confusing it with clipboard fallback. AXUIElement and InputMethodKit remain candidates for future compatibility improvements only after compatibility evidence shows CGEvent is insufficient.

   Alternative considered: jump straight to InputMethodKit. That would require a separate input-method installation and user workflow, making it too large for this integration change.

5. Scope macOS hotkey setup to ordinary chords plus bare right-side modifier activation.

   The first releaseable goal is reliable capture/validation/save/reset for ordinary activation chords from onboarding and settings, using WebView capture where sufficient and backend validation before persistence. Bare right-side modifiers (right Command, right Option, right Control) are the narrow low-level exception for macOS, registered through a CGEvent tap that observes their physical press/release. `CapsLock` is intentionally excluded: macOS exposes it only as a toggle with no observable hold, so it cannot form a reliable chord (see the optimize-hotkey-registration-flow change). Windows keeps its own low-level hook module.

   Alternative considered: support `CapsLock+<key>` on macOS. Rejected because CapsLock is a toggle and a true held chord is impossible without a Karabiner-class DriverKit virtual-HID extension.

6. Keep platform behavior behind coarse platform modules.

   Cross-platform differences should live behind macOS, Windows, and unsupported platform modules. Common Tauri/UI flows may consume capability or strategy values from those modules, but should not mix macOS and Windows hotkey capture, activation registration, permission, insertion, or diagnostics details through fine-grained platform checks in the middle of business logic.

   Alternative considered: add narrow `cfg` or platform-label checks at each call site. That is faster locally, but it makes Cmd/Caps behavior on macOS and native low-level behavior on Windows too easy to accidentally couple.

## Risks / Trade-offs

- Menu bar icon behavior can vary between development and bundled apps -> Verify both `pnpm tauri dev` and a signed/bundled macOS build where possible.
- Autostart state can drift if users change login items outside Nyvox -> Read actual backend state on settings open and after toggles instead of trusting only persisted settings.
- CGEvent insertion may report success while a target app ignores generated Unicode events -> Add app-level manual verification and path diagnostics; preserve text on detectable failures and document known non-detectable cases.
- WebView hotkey capture may not observe all desired macOS keys -> Restrict this change to ordinary chords and show a clear not-observable/unsupported message.
- Pause/resume can race with an active session -> Pausing should prevent new sessions, optionally cancel an active capture with the same preserved-text behavior, and keep settings/menu state consistent.

## Migration Plan

1. Add new persisted settings for launch-at-login and listening pause state, defaulting to disabled and listening enabled.
2. Add menu bar status item setup without changing existing window close behavior.
3. Add commands and UI for launch-at-login and listening state.
4. Extend onboarding and Input settings hotkey setup for macOS ordinary chords.
5. Keep platform-specific hotkey, permission, insertion, and diagnostics behavior behind platform modules.
6. Add insertion path diagnostics and manual compatibility documentation.
7. Validate with `cargo test --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`, and macOS manual checks.

Rollback is to disable status-item creation and autostart registration while leaving existing settings-window, hotkey, and insertion paths unchanged.

## Open Questions

- Should Pause cancel an active recording immediately or only block new hotkey starts after the current session completes?
- Which macOS app set should be the minimum release gate for CGEvent insertion compatibility?
- Should Launch at Login start hidden after onboarding is complete, or always show settings on first launch after update?
