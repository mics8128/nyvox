## 1. Tooling Spike And Verification Harness

- [x] 1.1 Confirm Windows build tooling for a TSF COM DLL: Rust `windows` crate feasibility, required crate type, DLL exports, MSVC target, and x64 scope
- [x] 1.2 Add a minimal Windows-only TSF TIP workspace member that builds a DLL with COM server exports and a stable CLSID/profile GUID
- [x] 1.3 Add developer register/unregister/status commands for COM registration and TSF `ITfInputProcessorProfiles::Register` / `AddLanguageProfile`
- [x] 1.4 Verify on a Windows machine that registration status reports COM server, language profile, and architecture state correctly

## 2. TSF Activation And Commit PoC

- [x] 2.1 Implement minimal `ITfTextInputProcessor` activation/deactivation and record active/inactive status without transcript logging
- [x] 2.2 Track focused `ITfDocumentMgr` / `ITfContext` enough to distinguish writable context, missing target, inactive service, and disconnected states
- [x] 2.3 Implement read-write edit session commit using `ITfInsertAtSelection::InsertTextAtSelection` for UTF-16 transcript text
- [x] 2.4 Add a local test command that sends `hello 測試 😀` through the active TSF service and reports success/error/elapsed without logging the phrase body
- [x] 2.5 Manually verify insertion in Notepad and record exact Windows version, architecture, registration command, and result

## 3. Nyvox App IPC Integration

- [x] 3.1 Define the Nyvox TSF IPC request/response schema with correlation id, timeout, success state, stable error code, and sanitized diagnostics
- [x] 3.2 Implement a local named pipe bridge in the TSF service for commit requests from the Nyvox app
- [x] 3.3 Add a Windows TSF client in `nyvox-platform-windows` that sends transcript commit requests and maps IPC/TSF failures to stable insertion errors
- [x] 3.4 Route Windows `OutputMode::AutoInsert` through TSF client when enabled; keep `OutputMode::ClipboardOnly` as the only automatic clipboard-writing path
- [x] 3.5 Ensure AutoInsert TSF failure preserves final text and never invokes clipboard fallback implicitly

## 4. Diagnostics And UI Surface

- [x] 4.1 Extend Windows readiness diagnostics with TSF registered/active/reachable/focused-context fields
- [x] 4.2 Surface TSF unavailable, inactive, disconnected, target-missing, timeout, and blocked-target states through existing stable HUD recovery behavior
- [x] 4.3 Add user-facing remediation text for registering/enabling Nyvox TSF without exposing transcript text
- [x] 4.4 Update privacy diagnostics to assert TSF AutoInsert does not read/write/snapshot/restore clipboard content

## 5. Packaging And Cleanup

- [x] 5.1 Add Windows packaging hooks or documented post-install commands for TSF registration after the developer registration tools are verified
- [x] 5.2 Add uninstall cleanup for TSF language profile and COM server registration
- [ ] 5.3 Verify unregister removes Nyvox TSF profile/COM status and leaves Windows input settings clean

## 6. Compatibility Verification

- [x] 6.1 Create a Windows TSF manual verification checklist covering Notepad, Edge/Chrome textarea, VS Code, Windows Terminal, Office or Teams, secure input, elevated target, and service inactive state
- [ ] 6.2 Run compatibility smoke tests and record which targets accept TSF insertion, reject edit sessions, or require fallback UX
- [x] 6.3 Run `cargo test`, Windows-targeted build checks, UI build, and `openspec validate add-windows-tsf-text-service --strict`
