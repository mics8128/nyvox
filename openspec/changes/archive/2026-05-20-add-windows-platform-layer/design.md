## Context

Nyvox currently has platform-neutral core crates and a Tauri shell, but `src-tauri` imports `nyvox-platform-macos` directly for readiness, permission requests, and insertion retry. The workspace also contains `nyvox_core::windows::WindowsStubInsertionAdapter`, and the archived `system-text-insertion` spec explicitly says Windows insertion returns `PlatformNotSupportedYet`.

The Windows layer must therefore solve two separate problems: provide real Windows platform behavior and stop the shell from treating macOS as the only platform. The existing capture runtime already uses cross-platform crates (`cpal`, `tauri-plugin-global-shortcut`) and should be reused unless Windows testing proves a specific gap.

## Goals / Non-Goals

**Goals:**

- Add `crates/nyvox-platform-windows` as the Windows adapter boundary.
- Compile the Tauri shell on macOS and Windows with platform-specific readiness, permission/remediation, credential storage labels, and insertion implementations selected behind `cfg`.
- Replace the production Windows insertion stub with a Windows adapter that supports auto-insert and clipboard-only output while preserving final text on failure.
- Keep diagnostics privacy-safe: no transcript body, clipboard payload, target app text, or API key in diagnostics.
- Preserve existing macOS behavior unless a shared abstraction is needed to remove direct macOS coupling.

**Non-Goals:**

- Linux support.
- Windows Store/MSIX release packaging.
- Local/offline speech recognition.
- Windows TSF deep integration, dictation-aware IME composition, or per-application custom insertion.
- A new UI architecture; only platform-aware labels/remediation should change.

## Decisions

### Decision 1: Add a peer Windows adapter crate

Create `crates/nyvox-platform-windows` rather than putting Win32 code inside `src-tauri` or `nyvox-core`.

Rationale: `nyvox-core` should remain platform-neutral and testable. `src-tauri` should orchestrate windows, IPC, and runtime state, not own Win32 insertion and readiness details. This mirrors the existing macOS adapter boundary and keeps future platform work discoverable.

Alternative considered: extend `nyvox_core::windows::WindowsStubInsertionAdapter`. That would keep the diff smaller, but it would pull production platform code into core and break the current architecture boundary.

### Decision 2: Introduce a small platform facade in `src-tauri`

Add a shell-local module such as `platform.rs` with `cfg(target_os = "macos")` and `cfg(target_os = "windows")` branches. It should expose common functions/types used by command handlers:

- `readiness_probe()`
- `insertion_adapter()`
- `retry_insertion(text)`
- `request_permission(kind)`
- `permission_remediation(kind)`
- `credential_source_label()`

Rationale: existing commands can stay mostly unchanged while imports stop referencing macOS-specific symbols directly. This also gives Linux/unsupported builds a clear compile-time fallback if needed.

Alternative considered: define a broad trait in `nyvox-core` for all platform services. That is premature because the current shell only needs a handful of seams and several operations are Tauri-specific.

### Decision 3: Windows insertion starts with clipboard + paste and a direct input fallback only when safe

For auto-insert, the Windows adapter should prefer a conservative path:

1. Verify a usable foreground target exists and is not a Nyvox window.
2. Snapshot clipboard text where available.
3. Write final text to the clipboard.
4. Synthesize `Ctrl+V` through Win32 input APIs.
5. Restore the clipboard within a bounded window and record save/restore counters without payloads.

A direct `SendInput` Unicode path can be implemented as an optimization/fallback only if it works reliably across common targets and still returns stable errors for blocked targets.

Rationale: clipboard+paste is more likely to work across Win32, Chromium, Electron, Office, and IME-aware text fields than raw Unicode key events. The existing spec already requires clipboard side-effect isolation, preserved text, and retry recovery.

Alternative considered: TSF first. TSF may be more semantically correct for some targets, but it is a larger integration and not necessary for the first usable Windows layer.

### Decision 4: Windows readiness reports capability state, not macOS-style permissions

Windows does not have macOS Accessibility/Input Monitoring panes. The Windows adapter should map readiness to the existing fields and stable error codes:

- microphone permission/device availability from the capture host and OS media privacy state where available;
- hotkey readiness from registration success/failure;
- insertion readiness from foreground target availability and integrity-level/UIPI restrictions where detectable;
- unsupported remediation strings instead of `x-apple.systempreferences:` URLs.

Rationale: the UI already expects readiness booleans. The implementation can keep the DTO stable while making copy and remediation platform-specific.

Alternative considered: add Windows-only diagnostic DTO fields immediately. That would expose more detail, but it would broaden UI/API changes before the core platform behavior is in place.

### Decision 5: Use Tauri keyring as the release credential abstraction on both platforms

Keep the current debug-only plaintext credential store, but treat release builds as OS-backed keyring on macOS and Windows through the existing Tauri keyring plugin. UI labels should say `keychain` on macOS and `credential-store` or equivalent on Windows.

Rationale: the product requirement is "no API keys in plain settings", not "macOS Keychain only". The plugin is already in use and avoids introducing a second credential stack for Windows.

Alternative considered: use Windows Credential Manager directly in the adapter crate. That gives tighter control but duplicates responsibility already owned by the Tauri plugin.

## Risks / Trade-offs

- [Clipboard restore can race with user clipboard changes] → restore within a short bounded window, count restore failures, and avoid recording payloads.
- [UIPI/elevated target blocks paste or input events] → return a stable insertion failure with preserved text and surface copy/retry recovery.
- [Global shortcut behavior differs on Windows] → add Windows manual verification for press/release and fallback chord behavior before treating push-to-talk as supported.
- [Windows microphone privacy APIs may be incomplete or version-dependent] → treat actual capture/device open failure as authoritative and keep diagnostics stable.
- [Tauri keyring backend behavior can differ by Windows environment] → fail closed with `CredentialStorageUnavailable` and never fall back to plain settings in release builds.
- [Direct input and IME behavior can be inconsistent] → keep clipboard+paste as the first supported path and leave TSF/IME-specific insertion for a later change.
