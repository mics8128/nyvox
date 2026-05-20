## Why

Current voice input is functional, but the critical path still waits too long between the user's last word and inserted text, and the runtime can still fall back to non-streaming behavior in cases where the product should prove and use a real streaming path. This change tightens the end-to-end flow for fastest practical dictation, while extending the capture tail by exactly 1.2 seconds so trailing speech is not clipped.

## What Changes

- Make production recognition streaming-first and require a verified streaming-capable endpoint for the optimized flow.
- Add a realtime capture-to-recognition path that opens a transcription stream when recording starts, appends microphone audio while the user is speaking, and commits the stream only after the required 1.2-second tail.
- Implement the 1.2-second tail as the fixed MVP default behind a named configuration seam, so a later change can expose it as a user-editable setting without rewriting the session lifecycle.
- Extend voice input end-of-speech capture by 1.2 seconds after the user's stop signal or VAD finalization before recognition is finalized.
- Optimize the hot path from capture finalization through streaming deltas, post-processing, insertion, and HUD updates to minimize avoidable buffering, thread hops, and UI delay.
- Add an explicit opt-in smoke test that uses the already saved Nyvox endpoint, model, language, and API key to run a real streaming transcription request against the API and verify delta/final event behavior.
- Record privacy-preserving performance diagnostics for tail capture duration, first-stream-delta latency, final transcript latency, insertion latency, and total hotkey-release-to-text-ready latency.
- Keep default local/unit test commands offline; real API streaming smoke tests must be manually invoked and must never persist raw audio, API keys, or transcript bodies in diagnostics.

## Capabilities

### New Capabilities
- `streaming-voice-input-performance`: Defines the optimized streaming voice input contract, latency budget, real API streaming smoke test, and privacy-safe performance diagnostics for the end-to-end path.

### Modified Capabilities
- `voice-capture-session`: Change stop/finalization behavior so the session extends capture by 1.2 seconds before submitting final audio for recognition.
- `speech-recognition-engine`: Tighten streaming recognition requirements and add the realtime audio append/commit contract so the optimized production path proves and uses real streaming instead of silently behaving like batch.
- `voice-recognition-runtime`: Require the runtime to drive HUD partials, finalization, post-processing, and insertion from the streaming result path with minimal avoidable delay.
- `voice-input-settings-diagnostics`: Add an opt-in saved-configuration streaming API test and show the latest privacy-safe streaming/performance result.

## Impact

- Rust capture/session runtime: post-roll/tail-capture timing, realtime audio frame fan-out, stop handling, event ordering, diagnostics timestamps.
- OpenAI-compatible engine: streaming capability enforcement, realtime transcription adapter, SSE/WebSocket event parsing diagnostics, first-delta/final metrics, real streaming smoke-test entrypoint.
- Tauri commands/settings: command or CLI path for opt-in smoke testing using persisted settings plus platform credential storage.
- UI/HUD/settings diagnostics: clearer streaming-required status, live partial behavior, latency metrics, and smoke-test result display.
- Tests: unit tests for timing/state behavior, mocked SSE tests for stream enforcement and latency metrics, and an opt-in live smoke test that uses saved credentials only when explicitly requested.
