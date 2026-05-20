## Why

The TSF commit path proved that Windows input services can be driven without clipboard mutation, but app-level E2E testing showed the TSF service/IPC path is not dependable enough to keep in the active runtime. Nyvox needs a lower-level Windows text insertion path that avoids clipboard mutation and avoids registering a visible input method.

## What Changes

- Make Windows AutoInsert use native `SendInput` Unicode text events, equivalent to AutoHotkey text-mode fallback, as the primary runtime path.
- Remove TSF registration, diagnostics, and helper crate from the active app/runtime surface.
- Preserve the clipboard-free guarantee for automatic insertion and keep clipboard handoff explicit.
- Add compatibility results for common Windows targets and classify accepted, unsupported, secure, elevated, focus-missing, and input-injection-blocked cases.
- Improve user/developer remediation guidance for Windows injection restrictions, elevated targets, and explicit clipboard recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `windows-platform-runtime`: Require app-level diagnostics to report native Unicode injection readiness.
- `system-text-insertion`: Require Windows AutoInsert E2E verification through native Unicode input injection without implicit clipboard mutation.

## Impact

- Windows platform adapter AutoInsert implementation.
- Tauri Windows runtime diagnostics and settings/HUD remediation copy.
- Windows TSF helper code and active docs/specs are removed from the main workspace surface.
- Manual and semi-automated Windows compatibility verification notes.
