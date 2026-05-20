## Context

Nyvox already has the main MVP path: global hotkey capture, VAD/session state, OpenAI-compatible recognition, streaming partials, post-processing, HUD events, and insertion. The current implementation starts recognition only after a completed `AudioSegment` exists, then sends that completed segment through `transcribe_stream`. That is usable, but it is not the fastest possible dictation experience: trailing words can be clipped when a user releases the hotkey quickly, and a supposedly streaming configuration can pass through the product without proving that real live audio streaming and delta events work from the saved API configuration.

The optimized flow should treat streaming as the product path, not as a cosmetic HUD improvement. The implementation must still be safe: live API smoke tests are explicitly invoked, use existing persisted settings and credential storage, and never become part of default offline checks.

## Goals / Non-Goals

**Goals:**
- Add an exact 1.2-second capture tail after stop/finalization signals before the realtime input buffer is committed.
- Start realtime recognition at recording start and stream microphone frames while capture is active, so recognition work overlaps with speech instead of waiting for a completed upload.
- Define measurable smoothness budgets for connection readiness, first delta, commit-to-final, HUD update cadence, and insertion handoff.
- Make the optimized production path require a verified streaming-capable provider/model and surface a clear blocked/downgraded state when streaming is unavailable.
- Minimize hotkey-release-to-text latency by removing avoidable buffering, duplicate post-processing, excess UI waits, and unnecessary thread hops after final transcript arrival.
- Provide an opt-in real API streaming smoke test that reads Nyvox's saved endpoint, model, language, and stored API key, then validates actual streaming delta and final events.
- Persist only privacy-safe timing/status metadata from the optimized path and smoke test.

**Non-Goals:**
- Adding a local/offline speech recognition engine.
- Replacing the existing HTTP/SSE backend entirely; it remains as the compatibility fallback and mocked-test harness.
- Storing raw audio or transcript bodies for diagnostics.
- Running live API tests by default in normal unit, UI, or CI checks.

## Decisions

### Decision 1: Apply the 1.2-second extension as a final capture tail

The stop signal still transitions the session toward recognition, but the capture worker keeps the microphone stream alive long enough to collect exactly an additional 1.2 seconds of normalized audio before building the final `AudioSegment`.

The MVP implementation keeps this value fixed, but it must live behind a named constant or internal setting field rather than being scattered as literals. Future UI configurability should be able to validate and persist a bounded tail duration while reusing the same session lifecycle and diagnostics stages.

Alternatives considered:
- Increase the existing `post_roll` default to 1.2 seconds only in settings. This is simpler, but it blurs user-configurable post-roll with a product-level finalization guarantee and risks being changed away accidentally.
- Wait 1.2 seconds in recognition after stopping the stream. This preserves timing but cannot recover trailing speech because the microphone is already closed.

### Decision 2: The smooth path is realtime audio streaming, not post-capture SSE upload

When a voice session starts, the runtime opens a realtime transcription session, resamples microphone frames to the provider's realtime input format, appends frames as they arrive, and emits partial transcript deltas to the HUD while the user is still speaking. On hotkey release or toggle stop, capture continues for exactly 1.2 seconds, then the runtime commits the input buffer and waits for the final completed transcript.

Alternatives considered:
- Keep the current multipart SSE path and optimize around it. This can validate streaming responses, but because the request starts only after capture ends, the 1.2-second tail becomes unavoidable user-visible latency before recognition even starts.
- Use server VAD as the sole turn boundary. This can be fast, but the product requirement is explicit: capture must extend 1.2 seconds after the user's stop signal. Client-controlled commit keeps that guarantee deterministic.

### Decision 3: Audio callback is isolated from network and UI work

The microphone callback only normalizes/copies frames into bounded in-memory queues. A dedicated capture worker performs VAD/buffer bookkeeping, and a dedicated realtime sender worker resamples/encodes/appends frames to the provider. If the realtime sender cannot keep up, the system records backpressure, fails or downgrades the optimized session with a stable error, and preserves the local captured audio buffer for explicit fallback instead of blocking the audio callback.

Alternatives considered:
- Send realtime append events directly from the audio callback. This has the lowest apparent latency, but any network, lock, allocation, or serialization stall can cause audio glitches.
- Use an unbounded queue. This hides stalls until memory and latency grow, making "smooth" sessions degrade unpredictably.

### Decision 4: Smoothness has explicit latency budgets

The optimized path targets these budgets on a healthy machine and network: first audio append queued within 50 ms of capture, realtime stream ready within 300 ms when warm or 1.2 s cold, HUD partial updates no more than 10 Hz with latest-text coalescing, first visible partial within 700 ms after speech reaches the provider, commit-to-final within 800 ms after the required 1.2-second tail, and insertion/HUD success dispatch within 150 ms after final post-processing. Diagnostics mark budget misses without storing content.

Alternatives considered:
- Only optimize qualitatively. That makes regressions hard to catch and gives no standard for "super smooth."
- Update the HUD for every provider delta. This can make UI feel noisy and wastes render time; coalescing latest stable text is smoother.

### Decision 5: Short utterances need a warm path, but not at all costs

After a saved configuration has passed realtime verification, Nyvox may pre-warm or keep alive a realtime-capable client/session for a short bounded idle window after startup, settings save, smoke test success, or a recent dictation. No raw audio is sent until recording starts, and the warm path must close on idle timeout, credential/settings change, network error, app suspend, or user privacy toggle. If pre-warm is unavailable, the capture ring buffer holds early audio until the realtime connection is ready.

Alternatives considered:
- Always open a realtime connection at app launch. This improves first-use latency but can waste quota/connection resources and surprise privacy-conscious users.
- Never warm. This is simpler, but very short commands will feel slow because connection setup competes with the utterance itself.

### Decision 6: Realtime readiness is separate from multipart SSE readiness

Nyvox will classify recognition capability as `realtime`, `batch+sse`, or `batch-only`. The optimized flow can be ready only in the `realtime` classification, proven by opening a realtime transcription session, appending audio, committing the input buffer, and receiving matching transcript events. The existing multipart `/audio/transcriptions` SSE path remains useful as `batch+sse`, but it is not sufficient for "optimized realtime ready."

Alternatives considered:
- Treat any streaming text response as optimized. This would let post-capture multipart SSE pass even though it cannot show partials during recording or hide connection/upload cost.
- Remove multipart SSE entirely. This would simplify behavior but unnecessarily break compatibility and test coverage.

### Decision 7: Realtime protocol adapter owns URL, schema, model mapping, and item correlation

The OpenAI-compatible realtime adapter derives a realtime endpoint separately from the multipart transcription URL, isolates provider schema differences inside the adapter, and uses manual turn boundaries by default. For OpenAI-compatible providers that require 24 kHz mono PCM realtime input, audio is converted directly from the device stream to that target format in one stateful pass. The adapter must correlate `input_audio_buffer.committed` item IDs with transcript delta/completed events and ignore events from stale or different items. Saved transcription model and realtime transcription model are allowed to differ only through an explicit compatibility mapping or setting that diagnostics displays; the runtime must not silently swap models.

Alternatives considered:
- Reuse `transcription_url()` and infer realtime URL by string replacement at call sites. That scatters provider-specific behavior and makes diagnostics misleading.
- Rely on provider event arrival order only. Realtime completion ordering across turns is not guaranteed, so item correlation is required for correctness.
- Always use server VAD. Server VAD can be a comparison/diagnostic mode later, but manual commit is required for the deterministic 1.2-second tail.

### Decision 8: Stateful resampling is part of the streaming path

Realtime audio conversion uses a streaming/stateful resampler that converts from the device's native rate/channel layout directly to the provider realtime target. The implementation must avoid a device-rate -> 16 kHz canonical -> 24 kHz realtime double conversion. The local retained buffer can still produce canonical 16 kHz WAV for explicit fallback or tests after capture.

Alternatives considered:
- Reuse the existing per-frame stateless canonical normalizer and upsample later. This is simpler but adds CPU work, boundary artifacts, allocation pressure, and avoidable latency.
- Add audio compression before realtime append. PCM bandwidth is acceptable for this product path; compression would add encode latency and provider compatibility risk.

### Decision 9: Streaming required means real stream semantics, not just `stream=true`

The optimized path is considered streaming-ready only when the saved configuration can complete an SSE request that emits at least one recognized streaming event shape and a final completion event, or a valid final event for very short/empty probe audio with explicit stream transport. A plain JSON batch response to a `stream=true` request is a failure for this capability.

Alternatives considered:
- Continue silently falling back to batch. This maximizes compatibility but violates the user's requirement to use streaming and makes latency regressions hard to detect.
- Reject all providers that do not emit partial deltas on a synthetic probe. That is too strict because short probe audio may legitimately produce only a final event.

### Decision 10: Live streaming smoke test uses existing saved config and credential

Expose a Tauri command and/or CLI/dev command that loads the same `PersistentSettingsStore`, platform credential, endpoint URL derivation, language, and model used by production recognition. The command opens the realtime transcription path, appends a very short generated in-memory PCM probe in multiple chunks, commits it, waits for the committed item and matching completed transcript event, records event counts and timing, and returns a stable success/failure result. It must be opt-in, visibly live, bounded in audio duration/timeouts, no-retry by default, and excluded from default test runs.

Alternatives considered:
- Require environment variables for the smoke test. This diverges from the actual app path and can hide bugs in settings/credential retrieval.
- Ask the UI to collect a separate key for testing. This creates a second secret path and raises leakage risk.

### Decision 11: Latency diagnostics are stage timings and queue health, not content logs

Capture and recognition record timestamps for session start, realtime connection ready, first audio append, first delta, stop signal, tail-start/tail-end, commit, committed item observed, final event, post-processing completion, insertion completion, and HUD success/failure emission. Diagnostics include duration values, provider classification, event counts, callback enqueue p95, append queue depth max, dropped/late frame counts, resample cost per audio second, HUD coalesced event counts, and stable error codes only.

Alternatives considered:
- Store raw transcript/audio snippets for debugging. This is more convenient but conflicts with Nyvox's privacy posture.
- Only log total latency. This is too coarse to identify whether delay came from tail capture, network, SSE parsing, post-processing, insertion, or HUD lifecycle.

## Risks / Trade-offs

- [Risk] The 1.2-second tail makes final insertion happen at least 1.2 seconds after the stop signal. -> Mitigation: overlap recognition with recording through realtime audio streaming, show partials during speech, and commit immediately after the tail so only finalization waits on the fixed tail.
- [Risk] Realtime connection setup can dominate short utterances. -> Mitigation: add a bounded warm path and an early-audio ring buffer so speech captured before connection readiness is still appended in order.
- [Risk] Realtime sender backpressure can either block capture or produce delayed transcripts. -> Mitigation: keep audio callback non-blocking, use bounded queues with diagnostics, and fail/downgrade deterministically when queue pressure exceeds budget.
- [Risk] Too many partial UI updates can feel jittery. -> Mitigation: coalesce partials, cap HUD update cadence, and keep final text authoritative.
- [Risk] Some OpenAI-compatible providers claim support for `stream=true` but return batch JSON. -> Mitigation: classify that as a streaming smoke failure and block optimized streaming status instead of silently accepting it.
- [Risk] Live smoke tests can spend user quota or fail due to network/provider state. -> Mitigation: keep the probe short, require explicit invocation, show that it is a live API request, and never run it in default checks.
- [Risk] A strict streaming requirement may reduce compatibility for batch-only endpoints. -> Mitigation: surface a clear diagnostics state and leave non-optimized/batch behavior as a separately labeled fallback only when the user explicitly opts out of optimized streaming.
- [Risk] Existing unmerged platform changes may touch the same capture/runtime files. -> Mitigation: keep implementation changes scoped and add tests at the core/engine boundaries before wiring UI.

## Migration Plan

1. Add the new constants/settings surface for final capture tail and streaming-required behavior while preserving existing saved settings schema compatibility.
2. Add bounded audio fan-out queues, realtime sender worker, backpressure diagnostics, and early-audio buffering.
3. Update capture finalization to collect the final 1.2-second tail before committing the realtime input buffer.
4. Add the realtime transcription adapter and keep the current HTTP/SSE transcription path as fallback/test coverage.
5. Add the opt-in saved-config streaming smoke command and settings diagnostics presentation.
6. Optimize the recognition-to-insertion hot path and add stage timing diagnostics.
7. Validate with unit tests, mocked realtime/SSE tests, HUD/event tests, and one explicit live streaming smoke test using the saved configuration.
