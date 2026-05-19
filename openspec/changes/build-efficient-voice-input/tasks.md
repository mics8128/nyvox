## 1. External Interface Verification

- [ ] 1.1a Verify OpenAI batch transcription contract for `POST /v1/audio/transcriptions`: supported models (`gpt-4o-transcribe`, `gpt-4o-mini-transcribe`, `whisper-1`), audio formats (`mp3, mp4, mpeg, mpga, m4a, wav, webm`), 25 MB file limit, `language`, `prompt`, `response_format` (json/text/srt/verbose_json/vtt vs json/text), and error codes
- [ ] 1.1b Verify OpenAI SSE streaming on the same endpoint: `stream=true` supported only on gpt-4o transcribe models, event names `transcript.text.delta` / `transcript.text.done`, and behavior when an OpenAI-compatible provider rejects `stream=true`
- [ ] 1.1c Verify OpenAI Realtime transcription endpoint `wss://api.openai.com/v1/realtime?intent=transcription`: PCM16 24 kHz input format, `input_audio_buffer.append`, `conversation.item.input_audio_transcription.delta/.completed`, `turn_detection` server_vad, `language` and `prompt` configuration (for the future Realtime milestone)
- [ ] 1.1d Build a capability smoke-test runner that classifies a configured OpenAI-compatible endpoint into `batch-only`, `batch+sse`, or `realtime`, and records the result in diagnostics
- [ ] 1.2 Verify macOS Accessibility-based text injection (CGEvent Unicode keyboard event, AXUIElement focused element, pasteboard fallback) and IMK requirements against Apple documentation, including TCC Accessibility / Input Monitoring permissions, bundle/entitlement, signing, and app compatibility notes
- [ ] 1.3 Verify Windows SendInput/clipboard-safe insertion and TSF requirements against Microsoft documentation (kept for future milestone; document only, no MVP implementation)
- [ ] 1.4 Verify Tauri v2 plugin behavior on macOS for `tauri-plugin-global-shortcut`, `tauri-plugin-keyring` (system keychain via the `keyring` crate), `tauri-plugin-macos-permissions`, capability/permission ACL, and Info.plist `NSMicrophoneUsageDescription` requirements
- [ ] 1.5 Verify `cpal` CoreAudio capture on macOS (callback model, native sample rates, lack of latency query API), and benchmark candidate VAD crates (`webrtc-vad`, `voice_activity_detector` with Silero V5 ONNX) on real microphone input
- [ ] 1.6 For each of 1.1–1.5, create a verification note in `openspec/changes/build-efficient-voice-input/notes/` with source links, checked date, constraints, error codes, permission requirements, and a minimal smoke test recipe

## 2. Project Skeleton and Core Types

- [ ] 2.1 Create Rust core module/crate structure for voice sessions, recognition engines, post-processing, insertion adapters, settings, and diagnostics
- [ ] 2.2 Define shared data types for audio segments, transcript results, language preferences, timing metrics, stable error codes, and session state events
- [ ] 2.3 Add feature flags or module boundaries so platform adapters and recognition backends can be compiled/tested independently; default build targets macOS only, Windows behind a feature flag with stub implementations
- [ ] 2.4 Add mock recognition engine and mock insertion adapter for deterministic end-to-end tests

## 3. Voice Capture Session

- [ ] 3.1 Implement voice session state machine with idle, starting, recording, recognizing, inserting, completed, failed, and cancelled states
- [ ] 3.2 Implement start, stop, cancel, and overlapping-session rejection behavior
- [ ] 3.3 Add microphone permission, Accessibility permission, and input device readiness checks with stable error codes (macOS first)
- [ ] 3.4 Implement bounded audio buffering with configurable minimum duration, maximum duration (default 60 s), pre-roll, and post-roll
- [ ] 3.5 Implement replaceable VAD interface with a simple initial energy-threshold strategy; reserve adapter slot for Silero/WebRTC after benchmark
- [ ] 3.6 Implement audio resampling pipeline that delivers 16 kHz mono int16 to the recognition layer regardless of capture sample rate
- [ ] 3.7 Define behavior when the hotkey fires while Nyvox's own settings window is focused (session must still start, never insert into Nyvox's own input fields)
- [ ] 3.8 Add unit tests for lifecycle transitions, cancellation, empty input, max duration, permission/device failures, and self-window-focus rejection

## 4. OpenAI-Compatible Recognition Backend

- [ ] 4.1 Define `SpeechRecognitionEngine` interface used by the capture pipeline, exposing both `transcribe_batch` and `transcribe_stream` paths
- [ ] 4.2 Implement OpenAI-compatible batch backend (`POST /v1/audio/transcriptions`) with configurable base URL, API key, model, timeout, language/profile, optional `prompt`, and optional headers
- [ ] 4.3 Serialize captured audio into a 16 kHz mono WAV multipart upload and map provider responses into common transcript results
- [ ] 4.4 Implement sanitized error handling for missing config, auth failure, rate limit, timeout, network unreachable, and incompatible response shape; all error variants carry stable codes for diagnostics
- [ ] 4.5 Implement provider capability smoke test that probes batch, SSE streaming, and (later) realtime support without storing audio or secrets
- [ ] 4.6 Implement SSE streaming path with `stream=true`, consuming `transcript.text.delta` / `transcript.text.done` events and emitting partial transcripts to the session; auto-fallback to batch when provider rejects streaming
- [ ] 4.7 Add tests using a mocked HTTP server for batch success, batch failure, SSE streaming success, SSE mid-stream error, and provider downgrade
- [ ] 4.8 Preserve local-recognition extension point without implementing Whisper.cpp in this change
- [ ] 4.9 Reserve interface slot for a Realtime WebSocket adapter (PCM16 24 kHz, `input_audio_buffer.append`, transcription delta/completed) — implementation deferred to a follow-up milestone

## 5. Text Post-Processing

- [ ] 5.1 Implement final transcript cleanup for whitespace, empty output, and duplicate spacing
- [ ] 5.2 Implement Traditional Chinese default output profile with Simplified-to-Traditional conversion where supported
- [ ] 5.3 Implement mixed Chinese/English spacing and punctuation formatting rules
- [ ] 5.4 Implement spoken punctuation command mapping for comma, period, question mark, and newline
- [ ] 5.5 Add user vocabulary hook for preferred terms, names, and domain phrases
- [ ] 5.6 Apply post-processing to both batch final transcripts and SSE partial deltas, ensuring partial deltas never produce visibly inconsistent intermediate output
- [ ] 5.7 Add tests for Traditional Chinese output, mixed-language formatting, punctuation commands, empty transcripts, vocabulary replacement, and partial-delta stability

## 6. System Text Insertion (macOS first)

- [ ] 6.1 Define `TextInsertionAdapter` interface and insertion result/error types
- [ ] 6.2 Implement platform-neutral mock insertion adapter for integration tests
- [ ] 6.3 Implement macOS MVP insertion adapter using a verified path from task 1.2 (CGEvent Unicode keyboard event, AXUIElement, or pasteboard fallback), with explicit error variants for unsupported targets
- [ ] 6.4 Provide Windows stub insertion adapter that returns a stable `PlatformNotSupportedYet` error and is excluded from MVP integration tests
- [ ] 6.5 Ensure insertion failures return final text and a stable error code so the UI can offer copy/retry actions instead of losing content
- [ ] 6.6 Add tests for successful insertion, no active target, empty text skip, insertion failure recovery, and Windows stub behavior
- [ ] 6.7 Keep IMK/TSF behind a separate adapter milestone gated by verification notes and a minimal PoC

## 7. Settings, Secrets, and Diagnostics

- [ ] 7.1 Implement persistent settings for hotkey behavior, language profile, endpoint base URL, selected model, capture limits, partial-transcript toggle, and backend selection; default model is `gpt-4o-mini-transcribe` against `https://api.openai.com`
- [ ] 7.2 Store API keys through `tauri-plugin-keyring` (macOS Keychain). When the system keychain is unavailable, refuse to persist the key and surface a clear error rather than falling back to plain config; allow an explicit `NYVOX_API_KEY` environment variable for dev with a UI badge that discloses the source
- [ ] 7.3 Implement settings validation and safe defaults for missing or unsupported values
- [ ] 7.4 Implement permission diagnostics for microphone, Accessibility, and Input Monitoring permissions on macOS, including remediation links to the relevant System Settings pane
- [ ] 7.5 Implement endpoint/model diagnostics with sanitized endpoint host, credential presence, provider capability classification (batch-only / batch+sse / realtime), and remediation metadata
- [ ] 7.6 Implement privacy-preserving performance diagnostics for capture, recognition, post-processing, and insertion timings, including network RTT and first-delta latency when streaming
- [ ] 7.7 Implement offline / network-unreachable handling: detect before sending, fail the session with a stable `NetworkUnreachable` error, and surface to the UI without losing the captured audio buffer in-session
- [ ] 7.8 Add tests that verify logs and exported diagnostics never include API keys, raw audio, or target application text by default

## 8. End-to-End Integration and UI Hooks

- [ ] 8.1 Wire hotkey/event entry point to voice capture, recognition, post-processing, and insertion pipeline
- [ ] 8.2 Expose session state events, partial transcript stream, and diagnostics to the Tauri UI layer
- [ ] 8.3 Add settings UI hooks for endpoint base URL, API key, model, language profile, hotkey, partial-transcript toggle, and capture limits
- [ ] 8.4 Add prominent user-facing disclosure that audio is sent to the configured OpenAI-compatible endpoint for MVP recognition, including endpoint host display
- [ ] 8.5 Add an end-to-end test with mock audio, mocked OpenAI-compatible endpoint (batch + SSE), post-processing, and mock insertion
- [ ] 8.6 Add manual verification checklist for macOS covering microphone/Accessibility permissions, endpoint validation, voice input, insertion in 5+ representative apps (Safari, Notes, Slack, VS Code, terminal), and failure recovery

## 9. Documentation and Decision Records

- [ ] 9.1 Document OpenAI-compatible endpoint configuration, supported request/response expectations, SSE streaming support status per model, and known provider compatibility limits
- [ ] 9.2 Document privacy behavior for remote recognition, API key storage via macOS Keychain, diagnostics scope, and debug audio opt-in policy
- [ ] 9.3 Record unresolved decisions for VAD model, macOS injection technique, IMK strategy, Windows MVP timing, and future local recognition backend
- [ ] 9.4 Rewrite `ARCHITECTURE.md` and `ROADMAP.md` as concept-level documents that defer to specs for the implementation source of truth, removing Whisper.cpp / privacy-first MVP language
