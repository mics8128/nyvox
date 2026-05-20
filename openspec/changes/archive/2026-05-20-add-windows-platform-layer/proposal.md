## Why

Nyvox is described as cross-platform and the core already has platform-neutral voice capture, recognition, insertion, settings, and diagnostics contracts, but the runnable product is still wired through the macOS platform adapter. The next step is to add a Windows platform layer so Windows builds can launch, diagnose readiness, capture through the existing runtime, store credentials through the OS-backed keyring, and insert or hand off final text without using the current unsupported stub.

## What Changes

- Add a Windows platform adapter crate and workspace wiring alongside `nyvox-platform-macos`.
- Select the platform adapter from `src-tauri` at compile time instead of directly depending on macOS-only readiness and insertion types.
- Replace the Windows insertion stub with a real Windows path that can write final text to the active target, preserve text on failure, and support clipboard-only output.
- Add Windows readiness diagnostics for microphone/input device, hotkey availability, insertion support, credential storage, and unsupported/blocked states using the existing stable error model.
- Use the Tauri keyring plugin as an OS-backed credential store on Windows release builds while keeping plaintext credential storage limited to debug builds.
- Update Windows-facing settings/onboarding copy and permission remediation so macOS System Settings links are not shown on Windows.
- Keep core recognition, post-processing, HUD event semantics, and the remote recognition disclosure unchanged.

## Capabilities

### New Capabilities
- `windows-platform-runtime`: Windows platform selection, startup behavior, OS-backed credential storage, and Windows readiness diagnostics for the Tauri runtime.

### Modified Capabilities
- `system-text-insertion`: Replace the Windows stub requirement with real Windows text insertion and clipboard handoff behavior.
- `voice-input-settings-diagnostics`: Generalize key storage and permission/readiness diagnostics from macOS-only wording to platform-specific macOS and Windows behavior.

## Impact

- `Cargo.toml` workspace membership and dependencies add a Windows adapter crate, expected at `crates/nyvox-platform-windows`.
- `src-tauri` platform imports, command handlers, diagnostics DTO mapping, retry insertion, permission request/open-settings behavior, and compile-time cfg boundaries change.
- `crates/nyvox-core` Windows stub usage is removed or kept only as a test/support fallback outside the production Windows path.
- Windows-specific dependencies may include `windows`/Win32 bindings and any small helper crates needed for clipboard or active-window integration.
- UI settings/onboarding text may need platform-aware remediation labels, but the existing settings sections and HUD event contract should remain intact.
