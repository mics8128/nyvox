## 1. Workspace and Platform Boundary

- [x] 1.1 Create `crates/nyvox-platform-windows` with crate metadata, Windows-only implementation modules, and non-Windows compile stubs where needed
- [x] 1.2 Add the Windows adapter crate to the workspace and wire dependencies without changing macOS adapter behavior
- [x] 1.3 Add a `src-tauri` platform facade that selects macOS or Windows readiness, insertion, permission remediation, and retry-insertion implementations behind `cfg`
- [x] 1.4 Remove direct macOS platform imports from shared Tauri command code and keep macOS-specific calls inside the facade

## 2. Windows Readiness and Diagnostics

- [x] 2.1 Implement Windows readiness probing for microphone/device availability using the same stable readiness report shape consumed by diagnostics
- [x] 2.2 Track Windows hotkey registration failure and fallback state so diagnostics can report the configured-key failure without blocking app startup
- [x] 2.3 Map Windows readiness failures to existing stable error codes and Windows-specific remediation text instead of macOS System Settings URLs
- [x] 2.4 Update UI DTO mapping and settings/onboarding copy so Windows does not show Accessibility/Input Monitoring language as macOS permissions

## 3. Windows Credential Storage

- [x] 3.1 Verify Tauri keyring behavior on Windows release builds and keep API keys out of plain settings files
- [x] 3.2 Generalize credential source labels so macOS shows Keychain and Windows shows OS credential storage without exposing secret values
- [x] 3.3 Add tests or narrow unit coverage for release credential-store failure mapping to `CredentialStorageUnavailable`

## 4. Windows Text Insertion

- [x] 4.1 Implement `WindowsInsertionAdapter` for `TextInsertionAdapter` with empty-text skip, clipboard-only copy, and preserved-text failure results
- [x] 4.2 Implement Windows auto-insert using foreground-target checks plus clipboard-and-paste insertion with bounded clipboard snapshot/restore
- [x] 4.3 Return stable insertion errors for no foreground target, clipboard unavailable, paste/input failure, and protected/elevated target restrictions
- [x] 4.4 Record insertion and clipboard isolation diagnostics without storing transcript text, clipboard payloads, or target application text
- [x] 4.5 Wire HUD retry insertion to the platform facade so Windows retries use the Windows adapter and macOS retries keep the current pasteboard path

## 5. Build and Runtime Integration

- [x] 5.1 Ensure `cargo check --workspace` passes on the current development platform after adding Windows cfg boundaries
- [x] 5.2 Ensure Windows-target checks compile for the workspace, or document the exact Windows-only dependency/toolchain blocker in the change notes
- [x] 5.3 Run `cargo test --workspace` and add focused adapter/facade tests for platform selection and error mapping
- [x] 5.4 Run `pnpm --dir ui build` if UI copy or DTO handling changes

## 6. Manual Windows Verification

- [ ] 6.1 On Windows, launch `pnpm tauri dev` and verify settings opens without macOS permission links or macOS terminology
- [ ] 6.2 Verify hotkey press/release behavior starts and stops capture with the fallback chord if the configured chord fails
- [ ] 6.3 Verify microphone capture produces HUD audio levels and stable errors when microphone access or devices are unavailable
- [ ] 6.4 Verify auto-insert into common targets such as Notepad, a browser text field, and an Electron app, including clipboard restoration
- [ ] 6.5 Verify protected/elevated targets fail with preserved final text and copy/retry recovery

## 7. OpenSpec Validation

- [x] 7.1 Run `openspec validate add-windows-platform-layer --strict`
- [x] 7.2 Update proposal/design/spec/tasks if validation or Windows verification reveals a contract mismatch
