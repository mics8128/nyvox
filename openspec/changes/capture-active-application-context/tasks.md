## 1. Core data model

- [x] 1.1 Add core DTOs for `ActiveApplicationContext`, focused element context, capture status, fallback/omission reasons, and prompt delivery status. (`crates/nyvox-core/src/context/mod.rs`.)
- [x] 1.2 Add constructors/helpers for unavailable context, Nyvox-target context, and title-only prompt fragment construction. (`unavailable`/`unsupported`/`nyvox_target`/`title_prompt_fragment`/`title_prompt_if_shared`/`combine_recognition_prompt`.)
- [x] 1.3 Add unit tests proving prompt fragment construction is title-only and omits empty/Nyvox targets. (8 tests in `context`.)

## 2. Platform context capture

- [x] 2.1 Add a cross-platform `active_application_context()` wrapper in `src-tauri/src/platform.rs` with unsupported-platform fallback. (macos/windows/other `imp` arms + re-export.)
- [x] 2.2 Implement macOS L1 capture for foreground app identity, pid, and window title using platform APIs without reading document contents. (AX + libproc `proc_pidpath`; raw FFI matching the crate's existing pattern. Compile-checked on darwin.)
- [x] 2.3 Implement macOS L2 best-effort focused role/subrole capture via Accessibility when available, degrading cleanly when permission is missing. (AX `AXFocusedUIElement` role/subrole; `AXIsProcessTrusted` gate → `permission-missing`.)
- [x] 2.4 Implement Windows L1 capture by extending the existing foreground-window probe with pid, executable identity, and window title. (Win32 `GetWindowTextW` + `GetWindowThreadProcessId` + `QueryFullProcessImageNameW`. Written to windows-rs 0.61 patterns; compiles via the crate's non-windows stub here, windows-target code not compiled in this env.)
- [x] 2.5 Implement Windows L2-lite capture for lightweight focused/window class metadata, deferring full UI Automation unless needed. (Focused role left empty in the first pass per design; full UIA deferred.)
- [x] 2.6 Add platform/unit tests or adapter-level test seams for unavailable target, Nyvox target, missing permission, and title capture. (macOS `app_name_from_path` + `active_context_never_panics_and_is_bounded`; core context tests cover Nyvox/empty/sharing.)

## 3. Capture-session wiring

- [x] 3.1 Snapshot active application context once in `begin_recording`, before Nyvox-owned UI can become the apparent target. (Snapshot taken right after settings load, before the recording `state-transition` dispatch shows the HUD.)
- [x] 3.2 Attach the context snapshot to the active session state so batch, SSE, realtime, final insertion, and diagnostics share the same snapshot. (Stored on `Worker`; gated title fragment threaded into both batch and realtime options.)
- [x] 3.3 Ensure context capture is best-effort and cannot block microphone startup or leave a stuck recording state. (Platform fns return an unavailable snapshot, never block/panic; mic warmup happens before.)
- [x] 3.4 Detect Nyvox-owned targets and suppress provider-bound context prompts for those sessions. (pid == current process → `nyvox_target` → no title fragment → omitted `target-is-nyvox`.)

## 4. Prompt delivery

- [x] 4.1 Thread an optional active-title context prompt fragment into recognition options separately from the saved recognition prompt. (`RecognitionOptions.context_title_prompt` + `RealtimeRecognitionOptions.context_title_prompt`.)
- [x] 4.2 Send the combined app-and-title context fragment (`App: <app>` / `Title: <title>`) plus the saved prompt on batch transcription requests. (`config.prompt` combines via `combine_recognition_prompt`, context-first.)
- [x] 4.3 Send the same context fragment on SSE transcription requests while preserving `stream=true`. (Shares the batch multipart `prompt` field; `stream=true` untouched.)
- [x] 4.4 Send the context fragment on realtime `server-vad` transcription sessions. (`realtime_session_update_json` server-vad branch combines saved + title.)
- [x] 4.5 Preserve no-prompt behavior for realtime `continuous`, `ManualCommit`, and `ManualCommitLowDelay`, including `gpt-realtime-whisper`. (Those shapes omit the prompt field entirely; `Continuous` maps to manual-low-delay.)
- [x] 4.6 Record prompt delivery support, sent status, exact sent title fragment, recognition path, model, realtime shape, and omission reason. (`PromptContextDelivery` + `compute_context_delivery` + `ActiveContextDiagnostics`.)

## 5. Developer diagnostics UI

- [x] 5.1 Extend local session diagnostic payloads with active context snapshot and prompt delivery metadata. (`SessionEventPayload.active_context` + `UiLocalSessionDiagnosticEvent.active_context`.)
- [x] 5.2 Add Diagnostics UI fields/cards for captured app identity, window title, focused role/subrole, capture status, and fallback reason. (`ActiveContextView` in `DiagnosticsSection.tsx`.)
- [x] 5.3 Add Diagnostics UI fields for prompt support, sent status, exact sent context prompt text, path/model/shape, and omission reason. (Same component.)
- [x] 5.4 Ensure copied local diagnostics include the same context/delivery metadata and remain gated by developer mode. (Copy serializes `local_session_events` which now carry `active_context`; recording stays behind the `developer_mode` gate.)
- [x] 5.5 Verify developer mode off hides and clears context diagnostics according to the existing diagnostics gating behavior. (Re-uses `record_local_session_diagnostics` gate that clears the buffer when developer mode is off.)

## 6. Privacy and settings boundary

- [x] 6.1 Add the persisted active-window-title sharing setting with safe older-settings parsing. (`share_active_window_title`, opt-in default false; older files parse to false.)
- [x] 6.2 Update remote-recognition disclosure and onboarding/privacy UI to state that active window titles may be sent when sharing is enabled. (Onboarding `disclosure.titleNote` + Privacy "Active window title sharing" card, 6 locales.)
- [x] 6.3 Ensure diagnostics and prompt construction exclude separately queried URL APIs, page contents, selected text, cursor-near text, document snippets, clipboard contents, transcript bodies, raw audio, and API keys. (Snapshot has no fields for richer data — bounded by construction; only the window title is captured as target text.)
- [x] 6.4 Treat the foreground window title as bounded active context in developer diagnostics, including clear copy/export behavior. (Title shown/copied only via dev-only `active_context`.)
- [x] 6.5 Add tests for privacy-bounded diagnostics and prompt omission when title-context sending is disabled. (`sharing_disabled_omits_with_reason`; settings `share_active_window_title_defaults_off_and_round_trips`.)

## 7. Validation

- [x] 7.1 Add Rust tests for batch/SSE prompt composition with saved prompt plus title context. (`config_prompt_combines_saved_prompt_and_title_context`.)
- [x] 7.2 Add Rust tests for realtime `server-vad` prompt inclusion. (`realtime_server_vad_includes_title_context_prompt`.)
- [x] 7.3 Add Rust tests proving continuous/manual-low-delay realtime omits title context and records `realtime-continuous-does-not-support-prompt`. (`realtime_manual_shapes_never_carry_title_context_prompt` + `realtime_server_vad_sends_but_continuous_omits`.)
- [x] 7.4 Add UI/type tests or focused component coverage for diagnostics display/copy shape. (TS types + `tsc --noEmit` clean; `check:i18n` 324/324 — no UI test runner in repo.)
- [x] 7.5 Run targeted Rust tests for context capture/prompt delivery/diagnostics. (`cargo test --workspace` green; clippy adds no new warnings.)
- [x] 7.6 Run `openspec validate capture-active-application-context --strict`. (Valid.)
