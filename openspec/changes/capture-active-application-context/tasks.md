## 1. Core data model

- [ ] 1.1 Add core DTOs for `ActiveApplicationContext`, focused element context, capture status, fallback/omission reasons, and prompt delivery status.
- [ ] 1.2 Add constructors/helpers for unavailable context, Nyvox-target context, and title-only prompt fragment construction.
- [ ] 1.3 Add unit tests proving prompt fragment construction is title-only and omits empty/Nyvox targets.

## 2. Platform context capture

- [ ] 2.1 Add a cross-platform `active_application_context()` wrapper in `src-tauri/src/platform.rs` with unsupported-platform fallback.
- [ ] 2.2 Implement macOS L1 capture for foreground app identity, pid, and window title using platform APIs without reading document contents.
- [ ] 2.3 Implement macOS L2 best-effort focused role/subrole capture via Accessibility when available, degrading cleanly when permission is missing.
- [ ] 2.4 Implement Windows L1 capture by extending the existing foreground-window probe with pid, executable identity, and window title.
- [ ] 2.5 Implement Windows L2-lite capture for lightweight focused/window class metadata, deferring full UI Automation unless needed.
- [ ] 2.6 Add platform/unit tests or adapter-level test seams for unavailable target, Nyvox target, missing permission, and title capture.

## 3. Capture-session wiring

- [ ] 3.1 Snapshot active application context once in `begin_recording`, before Nyvox-owned UI can become the apparent target.
- [ ] 3.2 Attach the context snapshot to the active session state so batch, SSE, realtime, final insertion, and diagnostics share the same snapshot.
- [ ] 3.3 Ensure context capture is best-effort and cannot block microphone startup or leave a stuck recording state.
- [ ] 3.4 Detect Nyvox-owned targets and suppress provider-bound context prompts for those sessions.

## 4. Prompt delivery

- [ ] 4.1 Thread an optional active-title context prompt fragment into recognition options separately from the saved recognition prompt.
- [ ] 4.2 Send the combined saved prompt plus `Current title: <title>` fragment on batch transcription requests.
- [ ] 4.3 Send the same context fragment on SSE transcription requests while preserving `stream=true`.
- [ ] 4.4 Send the context fragment on realtime `server-vad` transcription sessions.
- [ ] 4.5 Preserve no-prompt behavior for realtime `continuous`, `ManualCommit`, and `ManualCommitLowDelay`, including `gpt-realtime-whisper`.
- [ ] 4.6 Record prompt delivery support, sent status, exact sent title fragment, recognition path, model, realtime shape, and omission reason.

## 5. Developer diagnostics UI

- [ ] 5.1 Extend local session diagnostic payloads with active context snapshot and prompt delivery metadata.
- [ ] 5.2 Add Diagnostics UI fields/cards for captured app identity, window title, focused role/subrole, capture status, and fallback reason.
- [ ] 5.3 Add Diagnostics UI fields for prompt support, sent status, exact sent context prompt text, path/model/shape, and omission reason.
- [ ] 5.4 Ensure copied local diagnostics include the same context/delivery metadata and remain gated by developer mode.
- [ ] 5.5 Verify developer mode off hides and clears context diagnostics according to the existing diagnostics gating behavior.

## 6. Privacy and settings boundary

- [ ] 6.1 Add the persisted active-window-title sharing setting with safe older-settings parsing.
- [ ] 6.2 Update remote-recognition disclosure and onboarding/privacy UI to state that active window titles may be sent when sharing is enabled.
- [ ] 6.3 Ensure diagnostics and prompt construction exclude separately queried URL APIs, page contents, selected text, cursor-near text, document snippets, clipboard contents, transcript bodies, raw audio, and API keys.
- [ ] 6.4 Treat the foreground window title as bounded active context in developer diagnostics, including clear copy/export behavior.
- [ ] 6.5 Add tests for privacy-bounded diagnostics and prompt omission when title-context sending is disabled.

## 7. Validation

- [ ] 7.1 Add Rust tests for batch/SSE prompt composition with saved prompt plus title context.
- [ ] 7.2 Add Rust tests for realtime `server-vad` prompt inclusion.
- [ ] 7.3 Add Rust tests proving continuous/manual-low-delay realtime omits title context and records `realtime-continuous-does-not-support-prompt`.
- [ ] 7.4 Add UI/type tests or focused component coverage for diagnostics display/copy shape.
- [ ] 7.5 Run targeted Rust tests for context capture/prompt delivery/diagnostics.
- [ ] 7.6 Run `openspec validate capture-active-application-context --strict`.
