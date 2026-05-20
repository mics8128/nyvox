# TSF Tooling Verification Notes

Checked: 2026-05-21

## Local Toolchain

- Host: `x86_64-pc-windows-msvc`
- Installed target: `x86_64-pc-windows-msvc`
- `cargo check -p nyvox-windows-tsf-tip` passes.
- `cargo build -p nyvox-windows-tsf-tip` produces `target/debug/nyvox_windows_tsf_tip.dll`.

## Rust TSF Feasibility

- The Rust `windows` crate exposes TSF interfaces needed for the first slice, including `ITfTextInputProcessor`, `ITfInputProcessorProfileMgr`, `ITfCategoryMgr`, and `ITfInsertAtSelection`.
- The `#[implement]` macro requires an explicit `windows-core` dependency in this workspace.
- Registry APIs such as `RegCreateKeyExW` require the `Win32_Security` feature.
- Profile APIs using `HKL` require `Win32_UI_Input_KeyboardAndMouse`.

## Windows Chewing Reference

The `chewing/windows-chewing-tsf` reference uses:

- A separate `tip` DLL crate for COM exports and TSF service implementation.
- A separate `tsfreg` helper for registration.
- `ITfInputProcessorProfileMgr::RegisterProfile` rather than the older `ITfInputProcessorProfiles::AddLanguageProfile`.
- `ITfCategoryMgr::RegisterCategory` with `GUID_TFCAT_TIP_KEYBOARD` and related TIP capability categories.
- `ITfThreadMgrEventSink` / `ITfThreadFocusSink` for focus tracking.
- `ITfInsertAtSelection::InsertTextAtSelection` inside an `ITfEditSession` for insertion.

## Current Registration Result

- Per-user COM registration succeeds when run outside the sandbox:
  - `cargo run -p nyvox-windows-tsf-tip --bin nyvox-tsf-reg -- register-com E:\ProjectE\nyvox\target\debug\nyvox_windows_tsf_tip.dll`
  - Escalated status reports `com_registered=true`.
- Sandbox-local status does not see the escalated registry view, so status checks for registry work must be run in the same non-sandbox context.
- `register-categories` currently fails with `HRESULT 0x80004005`.
- `register-tsf` currently fails with `HRESULT 0x80004005`.

## Task 1.4 Verification

The user ran status from PowerShell after registration and reported:

```text
com_registered=true
profile_registered=true
arch=x86_64
```

This completes the first registration-status verification slice. The remaining installer work still needs a repeatable packaged/admin registration path.

## Task 2.5 Notepad Commit Verification

Checked: 2026-05-21

- OS/version evidence available from PowerShell: `Microsoft Windows NT 10.0.26200.0`
- Architecture: `AMD64` / Rust `x86_64`
- COM registration command:
  - `target-tsf-dev15\debug\nyvox-tsf-reg.exe register-com E:\ProjectE\nyvox\target-tsf-dev15\debug\nyvox_windows_tsf_tip.dll`
- Target setup:
  - Opened a fresh Notepad process after COM registration so Windows loaded the latest TSF DLL path.
  - Module inspection showed Notepad loaded `E:\ProjectE\nyvox\target-tsf-dev15\debug\nyvox_windows_tsf_tip.dll`.
- Test command:
  - `target-tsf-dev15\debug\nyvox-tsf-reg.exe activate-commit-test`
- Result:
  - `status=Inserted`
  - `error_code=None`
  - `elapsed_millis=38`
- Notes:
  - Existing long-lived processes retained older TSF DLL paths after COM registration changed. Fresh target processes are required while iterating on the DLL, or the host process must be restarted.
  - The successful path uses programmatic activation, commit through IPC/TSF edit session, then restores the previous active profile.
  - `ITfInputProcessorProfiles::EnableLanguageProfileByDefault` still reports `HRESULT 0x80004005`; the commit path succeeded without treating that best-effort step as fatal.

## en-US Profile Decision

Checked: 2026-05-21

- Nyvox TSF now treats the registered `en-US` profile (`0x0409`) as a stable TSF carrier. The spoken transcript remains Unicode text and does not depend on the profile language.
- Removed the zh-Hant-TW registration experiment to reduce profile-list churn and avoid ambiguous `HRESULT 0x80004005` registration failures.
- Re-verified with a fresh Notepad process after COM registration pointed at `target-tsf-dev17\debug\nyvox_windows_tsf_tip.dll`.
- Test command:
  - `target-tsf-dev17\debug\nyvox-tsf-reg.exe activate-commit-test`
- Result:
  - `status=Inserted`
  - `error_code=None`
  - `elapsed_millis=8`

## Diagnostics Slice

Checked: 2026-05-21

- Windows diagnostics now expose TSF readiness separately from microphone/hotkey fields:
  - registered
  - active profile
  - reachable IPC service
  - focused writable context
  - remediation key
  - clipboard-free AutoInsert assertion
- The readiness IPC probe sends an empty string only; it does not include transcript text.
- Windows AutoInsert maps TSF service disconnected, missing target, lost target, timeout, secure target, and internal failures to stable insertion errors. Existing HUD failure handling preserves final text.
- User-facing messages now distinguish missing text target from TSF target/service loss.
- TSF AutoInsert diagnostics explicitly report that the TSF path is clipboard-free. Clipboard mutation remains limited to explicit clipboard-only or user-initiated clipboard fallback paths.

## Packaging And Cleanup Slice

Checked: 2026-05-21

- Added `docs/windows-tsf.md` with developer post-install registration, status, activation smoke test, and uninstall cleanup commands.
- Added `docs/manual-verification-windows-tsf.md` with target compatibility checklist.
- Strengthened unregister cleanup to call:
  - `ITfInputProcessorProfiles::EnableLanguageProfile(false)`
  - `ITfInputProcessorProfiles::EnableLanguageProfileByDefault(false)`
  - `ITfInputProcessorProfiles::RemoveLanguageProfile`
  - `ITfInputProcessorProfileMgr::UnregisterProfile`
  - `ITfInputProcessorProfiles::Unregister`
  - `InstallLayoutOrTip(..., ILOT_UNINSTALL)`
  - Nyvox-owned `HKCU\Software\Microsoft\CTF` and `HKLM\Software\Microsoft\CTF` registry cleanup when permitted
- Verified after Administrator cleanup:
  - `com_registered=false`
  - `profile_registered=false`
  - no Nyvox GUID remains under `HKCU\Software\Microsoft\CTF`
  - no Nyvox GUID remains under `HKLM\Software\Microsoft\CTF`
  - `HKCU\Control Panel\International\User Profile` no longer references the Nyvox GUID
- Remaining cleanup caveat: `Get-WinUserLanguageList` still reported a stale `en-US` Nyvox input tip after CTF/input registry cleanup and after restarting `ctfmon`, `TextInputHost`, and Explorer. This appears to be Windows input profile cache state and needs sign-out/sign-in validation before task 5.3 can be marked complete.

## Verification Commands

Checked: 2026-05-21

- `cargo test --workspace` passed.
- `cargo check -p nyvox-windows-tsf-tip -p nyvox-platform-windows` passed.
- `cargo check --manifest-path src-tauri\Cargo.toml` passed.
- `pnpm --dir ui build` passed.
- `openspec validate add-windows-tsf-text-service --strict` passed.
