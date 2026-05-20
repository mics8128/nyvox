## Context

`nyvox-platform-windows` currently implements AutoInsert with a clipboard snapshot, `CF_UNICODETEXT`, and synthesized `Ctrl+V`. That satisfies insertion for simple targets but it still mutates the clipboard as an implementation detail.

TSF is a different integration shape: Nyvox cannot directly call one API from the Tauri process to commit text into every app. A TSF text service is a COM component loaded by TSF for focused text contexts. The Nyvox desktop app must send finalized transcript text to the active service instance, and the service must commit the text inside a TSF edit session.

Microsoft TSF APIs that shape this design:
- `ITfTextInputProcessor::Activate(ITfThreadMgr*, TfClientId)` initializes a text service instance for a TSF thread manager.
- `ITfInputProcessorProfiles::Register` and `AddLanguageProfile` register the service and language profile.
- `ITfContext::RequestEditSession` grants the edit cookie used by `ITfInsertAtSelection::InsertTextAtSelection`.

## Goals / Non-Goals

**Goals:**
- Add a Windows TSF text service path that commits finalized Nyvox transcript text without reading, writing, or restoring the clipboard.
- Provide a minimal registration and verification toolchain for Windows development machines before packaging.
- Add a local IPC protocol that lets the Nyvox app hand text to the active TSF service instance and receive success/failure.
- Surface stable failure states when TSF is not installed, not active, lacks focus/context, or cannot commit into the target.
- Keep AutoInsert failure recoverable by preserving final text for the HUD.

**Non-Goals:**
- Do not implement candidate windows, composition UI, prediction, language model UI, or vocabulary UI.
- Do not silently fall back to clipboard mutation from AutoInsert.
- Do not require TSF to replace the existing clipboard-only output mode.
- Do not guarantee insertion into elevated, secure, non-TSF, or policy-blocked targets until compatibility testing proves support.

## Decisions

### Decision 1: Build the first TSF component as a separate Windows-only native crate

Create a Windows-only component outside the normal Tauri runtime, owned by a new workspace member such as `crates/nyvox-windows-tsf-tip`. It will produce a COM-loadable DLL and small registration helpers.

Rationale: A TSF TIP has COM exports, registration rules, and process lifetime very different from `nyvox-platform-windows`. Keeping it separate prevents the Tauri app crate from becoming a COM server.

Alternative considered: implement TSF directly inside `nyvox-platform-windows`. Rejected because TSF loads text services into app/TSF-managed process contexts and needs DLL exports and registration behavior that do not fit a normal linked library.

### Decision 2: Start with a minimal commit-only TIP

The first TIP only accepts a complete transcript string and commits it at the current selection. It does not expose composition, candidates, or keystroke handling beyond activation/focus tracking needed for commit.

Rationale: Nyvox already owns speech recognition and post-processing. TSF should be the delivery mechanism first.

### Decision 3: Use TSF edit sessions and `ITfInsertAtSelection`

The TIP stores the focused `ITfDocumentMgr`/`ITfContext` where available. When IPC receives text, it requests a read-write edit session, then calls `ITfInsertAtSelection::InsertTextAtSelection` with `TF_IAS_NOQUERY`.

Rationale: This is the TSF-native insertion point and avoids pretending clipboard or keyboard events are text APIs.

Alternative considered: `ITfRange::SetText` on the current selection. Keep as fallback only if `ITfInsertAtSelection` is unavailable or compatibility testing requires it.

### Decision 4: Use a local named pipe IPC protocol for the first pass

The Nyvox app sends one request containing a correlation id and UTF-8 transcript text to a Nyvox-scoped local named pipe. The active TIP replies with success/failure and a stable error category.

Rationale: The TIP is loaded outside the Nyvox app process. Named pipes are available from Rust and C++/Win32, work without network firewall prompts, and keep the boundary local.

Alternative considered: localhost HTTP/WebSocket. Rejected for the first pass because it introduces firewall/network semantics for an in-machine text insertion path.

### Decision 5: AutoInsert prefers TSF and fails closed

On Windows, `OutputMode::AutoInsert` attempts TSF commit when TSF support is enabled and the service is reachable. If TSF is not reachable or commit fails, the adapter returns a stable insertion error with preserved text. It does not invoke clipboard fallback unless the user explicitly chooses clipboard-only or clicks a recovery action that is documented as clipboard handoff.

Rationale: The user asked specifically to avoid clipboard-based insertion.

### Decision 6: Registration starts as a developer tool before installer integration

The first implementation includes explicit register/unregister/status commands or scripts. Product installer integration comes after the TIP can insert text in Notepad and at least one modern editor/browser target.

Rationale: TSF registration can be machine/user/architecture-sensitive. A developer-controlled tool gives us fast diagnostics before baking behavior into NSIS/Tauri packaging.

## Risks / Trade-offs

- **[COM complexity]** Rust COM DLLs are easy to get subtly wrong. Mitigation: keep the first TIP tiny, test registration/load/unload separately, and consider a C++ shim if Rust COM export work stalls.
- **[Architecture and bitness]** TSF component registration may need x64/ARM64-specific artifacts. Mitigation: start with x64 Windows only and make architecture an explicit diagnostic.
- **[Active service requirement]** TSF services are only useful when registered and selected/active. Mitigation: readiness diagnostics must distinguish installed, enabled, active, connected, and focused-context states.
- **[Process lifetime]** The active TIP instance may live in another process and disappear when focus changes. Mitigation: IPC requests include timeouts and correlation ids; Nyvox preserves text on timeout.
- **[Target compatibility]** Some apps may not expose writable TSF contexts or may reject insertion. Mitigation: keep compatibility matrix and map failures to stable diagnostics.
- **[Installer cleanup]** Bad COM/TSF registration can leave stale input profiles. Mitigation: ship unregister/status tools before installer integration and require uninstall verification.

## Migration Plan

1. Add proposal/spec/tasks and validate the OpenSpec change.
2. Build a TSF registration/activation PoC that can prove the DLL is registered, activated by TSF, and visible in status diagnostics.
3. Add a commit-only edit-session PoC and verify insertion into Notepad.
4. Add IPC between Nyvox and the TIP and route Windows AutoInsert through it.
5. Add diagnostics and manual verification docs.
6. Integrate registration into packaging only after the developer tools are reliable.

Rollback is to unregister the TSF profile/COM server and restore Windows AutoInsert to the previous adapter behavior or a stable unsupported error.

## Open Questions

- Should the first TIP be pure Rust using `windows` crate COM support, or a small C++ COM DLL with Rust IPC shared code?
- Should TSF activation be opt-in behind a settings flag until installer behavior is proven?
- Which language profile should Nyvox register first: neutral English, current user locale, or a Nyvox-specific profile per supported language?
