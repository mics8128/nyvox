## Current Runtime Paths

Nyvox currently has these recognition/API paths:

1. **Batch**: upload a completed `AudioSegment` with the configured model using `transcribe_batch`.
2. **SSE**: upload a completed `AudioSegment` with `stream=true` using `transcribe_stream_required`.
3. **Realtime**: open a realtime transcription session, append live PCM frames, commit, and read realtime transcript events.

Fallback batch recovery is intentionally disabled in this change. If SSE or
realtime fails, the user sees that configured channel fail instead of silently
retrying another route.

The upload codec is not a separate connection mode; it is a request encoding choice inside the batch/SSE path:

- `WavPcm16` by default.
- `OggOpus` only when the fresh endpoint profile proves it for the current endpoint/model.

## Required Settings / Parameters

The explicit Test action needs the same inputs as actual voice recognition:

- Provider mode: default OpenAI vs custom OpenAI-compatible endpoint.
- Endpoint base URL.
- Secured API key credential.
- Primary recognition model.
- Explicit channel setting: `batch`, `sse`, or `realtime`.
- Fresh endpoint profile, when present: supported paths, realtime shape, Opus upload support, measured endpoint/model.
- Language preference.
- Recognition prompt.
- Partial transcript preference.
- Active-window-title sharing policy; for a settings-side test this should pass no active window title unless the user has explicitly opted in and the test has a safe synthetic context.

## Proposed Behavior

Field edits remain settings-only. The explicit Test button runs this sequence:

1. Save endpoint/model/provider mode.
2. Save typed API key when present.
3. Load the saved settings and secured credential.
4. Build the same `OpenAiCompatibleConfig` via `build_engine_config`.
5. Choose the test path from the saved explicit channel setting using the same decision rules as runtime:
   - `batch` sends batch.
   - `sse` sends SSE.
   - `realtime` opens the realtime session.
   - If the fresh profile proves the selected channel is unsupported, fail with an unsupported-channel result instead of switching channels.
6. Send one small synthetic audio segment through the selected path.
7. On success, persist only the capability that was actually proven by that request path; do not infer untested paths.
8. Return a terminal result with path, model role, and warnings.

## Path-Specific Checks

- **Batch**: send one small canonical WAV/PCM segment using the configured primary model.
- **SSE**: send one small canonical WAV/PCM segment with the configured primary model and require real stream events, not a silently ignored `stream=true`.
- **Realtime**: open the realtime session with the saved realtime shape, append synthetic audio frames, commit, and require a terminal realtime response.

## Open Questions / Constraints

- A silent clip may prove transport but not speech recognition quality. A short generated tone/silence avoids storing user audio but may produce empty text. The result should treat request completion as success, not require non-empty transcript.
- Custom endpoints may not implement `/v1/models`; discovery remains optional and must not block manual model entry.
- Actual realtime transcript deltas may require speech-like audio. The first implementation can validate session open/append/commit success; if that is too weak, add a synthetic spoken fixture later.
