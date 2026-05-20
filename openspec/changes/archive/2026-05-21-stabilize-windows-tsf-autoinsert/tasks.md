## 1. App E2E Validation

- [x] 1.1 Remove the current Nyvox TSF COM/profile/CTF registration and confirm status is clean.
- [x] 1.2 Run the Nyvox Windows app with `OutputMode::AutoInsert` enabled and verify final transcript text inserts into a fresh focused Notepad target through native Unicode input injection.
- [x] 1.3 Verify the app-level insertion result reports native Windows text injection success and elapsed time without logging transcript body.
- [x] 1.4 Document the app E2E smoke steps and expected pass/fail outputs in the manual Windows text insertion verification notes.

## 2. Native Runtime Diagnostics

- [x] 2.1 Expose native Windows insertion diagnostics with backend, availability, remediation, and clipboard-free status.
- [x] 2.2 Remove TSF diagnostics from the app-facing diagnostics payload and settings UI.
- [x] 2.3 Add focused failure mapping for target missing, target lost, blocked target, elevated/protected target, and input unavailable.

## 3. TSF Cleanup

- [x] 3.1 Unregister development TSF COM/profile/CTF state before deleting helper build outputs.
- [x] 3.2 Remove the TSF helper crate from the workspace.
- [x] 3.3 Remove active TSF docs/specs from the main workspace surface while keeping archive history intact.

## 4. Compatibility Matrix

- [x] 4.1 Record compatibility results for Notepad, a Chromium text area, VS Code, Windows Terminal, Office or Teams, a secure/password field, and an elevated target.
- [x] 4.2 Classify every tested target as supported, unsupported, secure/protected, elevated-blocked, stale-host, focus-missing, or unknown with recovery guidance.
- [x] 4.3 Mark which compatibility results are release-gating and which are documented limitations.

## 5. Clipboard Safety And Recovery

- [x] 5.1 Verify the Windows native AutoInsert path does not read, write, snapshot, restore, or paste through the clipboard.
- [x] 5.2 Verify clipboard-only mode still intentionally copies final text and does not invoke automatic insertion.
- [x] 5.3 Verify failed Windows AutoInsert preserves final text and requires explicit user action before clipboard handoff.

## 6. Validation And Archive Readiness

- [x] 6.1 Run Windows checks for the Windows platform crate, Tauri crate, UI build, and workspace tests relevant to the changed files.
- [x] 6.2 Run `openspec validate stabilize-windows-tsf-autoinsert --strict` and fix any proposal, task, or spec issues.
- [x] 6.3 Confirm macOS-impact risk remains limited to target-gated Windows code and record the macOS validation command or the reason it was not run.
- [x] 6.4 Archive only after app E2E is accepted, cleanup behavior is documented, compatibility results are recorded, and strict validation passes.
