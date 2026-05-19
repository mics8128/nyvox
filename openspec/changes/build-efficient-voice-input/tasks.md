## 1. External Interface Verification

- [x] 1.1a Verify OpenAI batch transcription contract for `POST /v1/audio/transcriptions`: supported models (`gpt-4o-transcribe`, `gpt-4o-mini-transcribe`, `whisper-1`), audio/container formats (`mp3, mp4, mpeg, mpga, m4a, wav, webm`), 25 MB file limit, `language`, `prompt`, `response_format` (json/text/srt/verbose_json/vtt vs json/text), and error codes; record which formats are safe for the MVP WAV encoder and which require future compressed encoders
- [x] 1.1b Verify OpenAI SSE streaming on the same endpoint: `stream=true` supported only on gpt-4o transcribe models, event names `transcript.text.delta` / `transcript.text.done`, behavior with WAV multipart payloads, and behavior when an OpenAI-compatible provider rejects `stream=true`
- [x] 1.1c Verify OpenAI Realtime transcription endpoint `wss://api.openai.com/v1/realtime?intent=transcription`: PCM16 24 kHz input format, `input_audio_buffer.append`, `conversation.item.input_audio_transcription.delta/.completed`, `turn_detection` server_vad, `language` and `prompt` configuration (for the future Realtime milestone)
- [x] 1.1d Build a capability smoke-test runner that classifies a configured OpenAI-compatible endpoint into `batch-only`, `batch+sse`, or `realtime`, records accepted upload container/codec support where discoverable, and records the result in diagnostics
- [x] 1.2 Verify macOS Accessibility-based text injection against Apple documentation for the MVP-selected paths (Decision 22): CGEvent Unicode keyboard event (primary), pasteboard + synthesized ⌘V with clipboard save/restore (fallback). Investigate AXUIElement direct value injection only enough to record why it is deferred. Cover TCC Accessibility / Input Monitoring permissions, bundle/entitlement, signing, Secure Input Field detection (`IsSecureEventInputEnabled` or equivalent), and per-app compatibility notes
- [x] 1.3 Verify Windows SendInput/clipboard-safe insertion and TSF requirements against Microsoft documentation (kept for future milestone; document only, no MVP implementation)
- [x] 1.4 Verify Tauri v2 plugin behavior on macOS for `tauri-plugin-global-shortcut`, `tauri-plugin-keyring` (system keychain via the `keyring` crate), `tauri-plugin-macos-permissions`, capability/permission ACL, and Info.plist `NSMicrophoneUsageDescription` requirements
- [x] 1.5 Verify `cpal` CoreAudio capture on macOS (callback model, native sample rates, lack of latency query API), and benchmark candidate VAD crates (`webrtc-vad`, `voice_activity_detector` with Silero V5 ONNX) on real microphone input
- [x] 1.6 For each of 1.1–1.5, create a verification note in `openspec/changes/build-efficient-voice-input/notes/` with source links, checked date, constraints, error codes, permission requirements, and a minimal smoke test recipe

## 2. Project Skeleton and Core Types

- [x] 2.1 Create Rust core module/crate structure for voice sessions, recognition engines, post-processing, insertion adapters, settings, and diagnostics
- [x] 2.2 Define shared data types for canonical audio segments, upload-encoded payload metadata, transcript results, language preferences, timing metrics, stable error codes, and session state events
- [x] 2.3 Add feature flags or module boundaries so platform adapters and recognition backends can be compiled/tested independently; default build targets macOS only, Windows behind a feature flag with stub implementations
- [x] 2.4 Add mock recognition engine and mock insertion adapter for deterministic end-to-end tests

## 3. Voice Capture Session

- [x] 3.1 Implement voice session state machine with idle, starting, recording, recognizing, inserting, completed, failed, and cancelled states
- [x] 3.2 Implement start, stop, cancel, and overlapping-session rejection behavior
- [x] 3.3 Add microphone permission, Accessibility permission, and input device readiness checks with stable error codes (macOS first)
- [x] 3.4 Implement bounded audio buffering with configurable minimum duration, maximum duration (default 60 s), pre-roll, and post-roll
- [x] 3.5 Implement replaceable VAD interface with a simple initial energy-threshold strategy; reserve adapter slot for Silero/WebRTC after benchmark
- [x] 3.6 Implement audio resampling pipeline that delivers 16 kHz mono int16 to the recognition layer regardless of capture sample rate
- [x] 3.7 Define behavior when the hotkey fires while Nyvox's own settings window is focused (session must still start, never insert into Nyvox's own input fields)
- [x] 3.8 Add unit tests for lifecycle transitions, cancellation, empty input, max duration, permission/device failures, and self-window-focus rejection
- [x] 3.9 Implement hotkey activation modes (push-to-talk and toggle) with default push-to-talk; ensure mode changes apply only to subsequent sessions
- [x] 3.10 Implement VAD-vs-hotkey precedence: in push-to-talk, VAD silence finalizes the current utterance segment but does not stop the session; in toggle, VAD may finalize segments while recording continues until the user toggles off or max duration is reached; apply post-roll on every stop path
- [x] 3.11 Define and emit a single ordered `SessionEvent` stream with monotonic sequence numbers covering state transitions, audio level samples (during recording), and segment-ready notifications; make audio level events drop-tolerant while guaranteeing state and segment events are never dropped, and record drop counts in diagnostics
- [x] 3.12 Implement silence-only short-circuit: when VAD reports no speech segments above the configured energy and minimum-duration thresholds, complete the session with an empty-input result without invoking the recognition engine, and record the short-circuit in diagnostics
- [x] 3.13 Implement terminal-state reset: after Failed or Cancelled, release capture resources, clear in-memory buffers (except those explicitly preserved for an in-session retry), and return to Idle within a bounded reset window; force release with a stable reset-timeout error if the window elapses; reject hotkey activations during reset with a transient busy error
- [x] 3.14 Add unit tests for push-to-talk release stop, toggle stop, VAD-while-held segment finalization, post-roll preservation, event-stream ordering and drop policy, silence-only short-circuit, and terminal-state reset including reset-timeout

## 4. OpenAI-Compatible Recognition Backend

- [x] 4.1 Define `SpeechRecognitionEngine` interface used by the capture pipeline, exposing both `transcribe_batch` and `transcribe_stream` paths
- [x] 4.2 Implement OpenAI-compatible batch backend (`POST /v1/audio/transcriptions`) with configurable base URL, API key, model, timeout, language/profile, optional `prompt`, optional headers, and selected upload encoder (default `wav-pcm16`)
- [x] 4.3 Define an `UploadAudioEncoder` boundary that accepts canonical 16 kHz mono int16 PCM and returns provider upload payload bytes plus content type, filename/extension, encoded size, duration, and codec/container metadata
- [x] 4.4 Implement the MVP `wav-pcm16` upload encoder and use it for both batch transcription and SSE transcription requests
- [x] 4.5 Reserve encoder slots for future WebM/Opus, M4A/AAC, MP3, or provider-specific compressed uploads, gated by provider capability probing and benchmark results; do not implement compressed encoders in this change
- [x] 4.6 Map provider responses into common transcript results after upload encoding succeeds
- [x] 4.7 Implement sanitized error handling for missing config, auth failure, rate limit, timeout, network unreachable, encoder failure, unsupported upload format, and incompatible response shape; all error variants carry stable codes for diagnostics
- [x] 4.8 Implement provider capability smoke test that probes batch, SSE streaming, accepted MVP WAV upload behavior, and (later) realtime support without storing audio or secrets
- [x] 4.9 Implement SSE streaming path with `stream=true`, consuming `transcript.text.delta` / `transcript.text.done` events and emitting partial transcripts to the session; auto-fallback to batch when provider rejects streaming
- [x] 4.10 Add tests using a mocked HTTP server for WAV encoder metadata, batch success, batch failure, SSE streaming success, SSE mid-stream error, unsupported upload format, and provider downgrade
- [x] 4.11 Preserve local-recognition extension point without implementing Whisper.cpp in this change
- [x] 4.12 Reserve interface slot for a Realtime WebSocket adapter (PCM16 24 kHz, `input_audio_buffer.append`, transcription delta/completed) — implementation deferred to a follow-up milestone
- [x] 4.13 Implement partial transcript event ordering: stamp every SSE delta with a monotonically increasing per-request sequence number, drop out-of-order deltas with diagnostic recording, and ignore any delta or completed event arriving after a completed event for the same request
- [x] 4.14 Implement the recognition retry/backoff policy: bounded retries with exponential backoff on 5xx and connection reset, honor 429 retry hints up to a configured maximum wait, apply configured default backoff on 429 without a hint, do not retry 401/403/quota-exhausted, and on SSE failure after partials with retry budget exhausted, fall back to a single batch attempt on the same audio while preserving delivered partials and marking the result as recovered-via-batch in diagnostics
- [x] 4.15 Surface rate-limit waits to the session/UI so the HUD can show a paused-by-rate-limit state instead of an unexplained delay
- [x] 4.16 Add tests for delta sequence ordering, out-of-order delta drop, delta-after-completed handling, 5xx retry with backoff, 429 with and without retry hint, 401/403/quota no-retry, and SSE-to-batch recovery

## 5. Text Post-Processing

- [x] 5.1 Implement final transcript cleanup for whitespace, empty output, and duplicate spacing
- [x] 5.2 Implement Traditional Chinese default output profile with Simplified-to-Traditional conversion where supported
- [x] 5.3 Implement mixed Chinese/English spacing and punctuation formatting rules
- [x] 5.4 Implement spoken punctuation command mapping for comma, period, question mark, and newline
- [x] 5.5 Add user vocabulary hook for preferred terms, names, and domain phrases
- [x] 5.6 Apply post-processing to both batch final transcripts and SSE partial deltas, ensuring partial deltas never produce visibly inconsistent intermediate output
- [x] 5.7 Add tests for Traditional Chinese output, mixed-language formatting, punctuation commands, empty transcripts, vocabulary replacement, and partial-delta stability

## 6. System Text Insertion (macOS first)

- [x] 6.1 Define `TextInsertionAdapter` interface and insertion result/error types
- [x] 6.2 Implement platform-neutral mock insertion adapter for integration tests
- [x] 6.3 Implement macOS MVP insertion adapter with CGEvent Unicode keyboard event as the primary path and pasteboard + synthesized ⌘V (with clipboard save/restore per Decision 17) as the fallback path triggered by user action on the HUD failure-recovery surface (per Decision 22); skip AXUIElement direct injection in MVP; expose explicit error variants for unsupported targets and `SecureInputBlocked`
- [x] 6.4 Provide Windows stub insertion adapter that returns a stable `PlatformNotSupportedYet` error and is excluded from MVP integration tests
- [x] 6.5 Ensure insertion failures return final text and a stable error code so the UI can offer copy/retry actions instead of losing content
- [x] 6.6 Add tests for successful insertion, no active target, empty text skip, insertion failure recovery, and Windows stub behavior
- [x] 6.7 Keep IMK/TSF behind a separate adapter milestone gated by verification notes and a minimal PoC
- [x] 6.8 If the macOS adapter uses a pasteboard-based path under auto-insert, snapshot the existing clipboard before writing and restore it within a bounded window after the paste keystroke; restore the snapshot on paste failure; ensure clipboard-only mode bypasses save/restore and that non-pasteboard adapter paths never touch the clipboard; record save/restore in diagnostics without storing the clipboard payload
- [x] 6.9 Implement Secure Input Field detection on macOS (via `IsSecureEventInputEnabled` or equivalent) and abort automatic insertion with a stable `SecureInputBlocked` error code while preserving the final text; require explicit user action for any clipboard handoff from the failure recovery surface; allow retry once the secure state clears
- [x] 6.10 Add tests for clipboard save/restore under pasteboard fallback (success and paste failure), clipboard-only mode bypass, non-pasteboard path leaving clipboard untouched, `SecureInputBlocked` error path, and retry after secure state clears

## 7. Settings, Secrets, and Diagnostics

- [ ] 7.1 Implement persistent settings for hotkey behavior, language profile, endpoint base URL, selected model, capture limits, partial-transcript toggle, backend selection, output mode (`auto-insert` / `clipboard-only`), onboarding completion, and remote-disclosure acknowledgement; default model is `gpt-4o-mini-transcribe` against `https://api.openai.com`
- [ ] 7.2 Store API keys through `tauri-plugin-keyring` (macOS Keychain). When the system keychain is unavailable, refuse to persist the key and surface a clear error rather than falling back to plain config; allow an explicit `NYVOX_API_KEY` environment variable for dev with a UI badge that discloses the source
- [ ] 7.3 Implement settings validation and safe defaults for missing or unsupported values
- [ ] 7.4 Implement permission diagnostics for microphone, Accessibility, and Input Monitoring permissions on macOS, including remediation links to the relevant System Settings pane
- [ ] 7.5 Implement endpoint/model diagnostics with sanitized endpoint host, credential presence, provider capability classification (batch-only / batch+sse / realtime), selected upload encoder, accepted upload format metadata where known, and remediation metadata
- [ ] 7.6 Implement privacy-preserving performance diagnostics for capture, upload encoding, recognition, post-processing, and insertion timings, including encoded payload size, network RTT, and first-delta latency when streaming
- [ ] 7.7 Implement offline / network-unreachable handling: detect before sending, fail the session with a stable `NetworkUnreachable` error, and surface to the UI without losing the captured audio buffer in-session
- [ ] 7.8 Add tests that verify logs and exported diagnostics never include API keys, raw audio, or target application text by default

## 8. HUD, Onboarding, End-to-End Integration, and UI Hooks

- [ ] 8.1 Wire hotkey/event entry point to voice capture, recognition, post-processing, and insertion pipeline
- [ ] 8.2 Expose session state events, audio level/waveform data, partial transcript stream, output results, and diagnostics to the Tauri UI layer
- [ ] 8.3 Implement the MVP HUD/pill shell and state rendering for recording, recognizing, inserting, success, failure, and cancelled states
- [ ] 8.4 Implement HUD recording view with live audio level/waveform, elapsed timer, sanitized endpoint host, and cancel affordance
- [ ] 8.5 Implement HUD recognizing view with batch waiting state and SSE partial transcript display when available
- [ ] 8.6 Implement HUD success toast and failure recovery card with preserved text, stable error category, Copy, Retry Insert, and Close actions
- [ ] 8.7 Implement first-run onboarding flow for remote-recognition disclosure, endpoint/API key/model setup, capability test, permissions, hotkey setup, and test dictation
- [ ] 8.8 Add settings UI hooks and layout sections for General, Recognition, Input, Output, Privacy, Diagnostics, and Advanced/Future features
- [ ] 8.9 Add output mode UI for `auto-insert` and `clipboard-only`; reserve `preview-first` as hidden/disabled future mode without implementing a preview editor in this change
- [ ] 8.10 Add prominent user-facing disclosure that audio is sent to the configured OpenAI-compatible endpoint for MVP recognition, including endpoint host display in onboarding, settings, and active HUD
- [ ] 8.11 Add basic diagnostics cards for permissions, provider capability, upload encoder, network reachability, and last session timings; reserve advanced diagnostics as an expandable/future surface without raw-audio persistence
- [ ] 8.12 Keep debug audio retention, full vocabulary manager UI, and advanced diagnostics behind explicit future/disabled surfaces; MVP must not imply they are fully implemented
- [ ] 8.13 Add an end-to-end test with mock audio, WAV upload encoding, mocked OpenAI-compatible endpoint (batch + SSE), HUD state events, post-processing, selected output mode, and mock insertion
- [ ] 8.14 Add manual verification checklist for macOS covering first-run onboarding, HUD states, microphone/Accessibility/Input Monitoring permissions, endpoint validation, voice input, insertion in 5+ representative apps (Safari, Notes, Slack, VS Code, terminal), clipboard-only mode, and failure recovery
- [ ] 8.15 Wire the capture `SessionEvent` stream to the Tauri UI layer with explicit back-pressure semantics (audio level drops first; state and segment events guaranteed) and surface drop counts in diagnostics
- [ ] 8.16 Add Input settings UI for activation mode selection (push-to-talk / toggle) with push-to-talk as default
- [ ] 8.17 Add HUD rate-limit state rendering that consumes the engine's paused-by-rate-limit signal so the user can see why recognition is waiting
- [ ] 8.18 Extend the manual verification checklist with: push-to-talk release stop, toggle stop, silence-only short-circuit (no speech detected outcome), Secure Input Field block (password field across at least two apps), and clipboard preservation after pasteboard insertion

## 9. Documentation and Decision Records

- [ ] 9.1 Document OpenAI-compatible endpoint configuration, supported request/response expectations, default WAV upload encoder behavior, future compressed encoder slots, SSE streaming support status per model, and known provider compatibility limits
- [ ] 9.2 Document privacy behavior for remote recognition, API key storage via macOS Keychain, HUD endpoint disclosure, diagnostics scope, and debug audio opt-in policy
- [ ] 9.3 Record unresolved decisions for VAD model, macOS injection technique, IMK strategy, Windows MVP timing, future local recognition backend, preview-first UX, debug retention UX, vocabulary manager scope, and advanced diagnostics scope
- [x] 9.4 Rewrite `ARCHITECTURE.md` and `ROADMAP.md` as concept-level documents that defer to specs for the implementation source of truth, removing Whisper.cpp / privacy-first MVP language
