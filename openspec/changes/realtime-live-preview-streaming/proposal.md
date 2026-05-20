## Why

The realtime path never shows live, during-speech transcript preview, even though the HUD is built to render it and the endpoint is classified `realtime`. Two defects combine:

1. **No streaming is triggered during speech.** The realtime session is opened with `turn_detection: null` and the runtime sends a single manual `input_audio_buffer.commit` only on key release. OpenAI-compatible transcription models (`gpt-4o-transcribe`, `gpt-4o-mini-transcribe`) begin transcribing the buffer **when it is committed**, so with one end-of-session commit every delta arrives in a burst at finalization and is immediately superseded by the final insert.
2. **During-capture deltas would be dropped anyway.** The worker keeps only deltas whose `item_id` equals the manually-committed item, but during capture there is no committed item yet, so any streamed delta is discarded.

Separately, the realtime model is mirrored from the single batch `model` field. Setting `model` to a realtime-only streaming model (`gpt-realtime-whisper`) makes the capability scan's HTTP `/audio/transcriptions` probe fail with `ProviderIncompatible`, because that model is not valid on the multipart endpoint. There is no way to use a batch-valid model for `/audio/transcriptions` and a streaming model for realtime at the same time.

We will make the realtime path stream transcript deltas during capture (server VAD producing per-segment deltas with the existing transcribe models), accumulate the segments of one push-to-talk hold and insert exactly once on release, and decouple the realtime model from the batch model so a streaming-capable realtime model can be used without breaking the batch/SSE probe.

## What Changes

- Open the realtime transcription session with provider turn detection appropriate to the realtime model so transcript deltas stream during capture: server VAD (`turn_detection: {type: "server_vad"}`) for `gpt-4o(-mini)-transcribe`, which emits per-segment deltas at speech pauses; manual-commit streaming for `gpt-realtime-whisper`, which streams continuously.
- Accept during-capture deltas: establish the current segment's item identifier from the first transcription event of that segment (delta or buffer-committed), not only from a manual commit acknowledgement, so streamed deltas reach the HUD while recording.
- Accumulate multiple segments within one push-to-talk hold: completed segments append to an accumulated transcript; the in-flight segment's coalesced deltas extend the live preview. The HUD shows cumulative text (accumulated segments + current segment), not just the latest delta chunk.
- Finalize exactly once on release: after the fixed 1.2-second tail, flush the trailing audio (manual commit of the remaining buffer), wait for the final segment's completed event, then post-process and insert the full accumulated transcript a single time. Intermediate segment-completed events never trigger insertion.
- **Decouple batch and realtime models.** Keep `model` as the batch/SSE/`/audio/transcriptions` model; add a persisted realtime model that defaults to mirroring `model` (so existing behavior is unchanged) and can be set (developer mode) to a realtime-only streaming model such as `gpt-realtime-whisper`. The capability scan probes the batch endpoint with `model` and the realtime endpoint with the realtime model.
- Preserve capability gating and the single-terminal-outcome guard; batch/SSE paths and their post-release progressive reveal are unchanged.

## Capabilities

### New Capabilities
<!-- None. This refines existing realtime behavior and the model configuration seam. -->

### Modified Capabilities
- `speech-recognition-engine`: Realtime contract switches from a single manual turn boundary to provider turn-detection streaming; the current segment item is established from the first transcription event; multiple segments per session are permitted; the realtime model is resolved independently of the batch model so a realtime-only model can be used.
- `voice-recognition-runtime`: Streaming partials feed the HUD during capture (cumulative across segments); stop/tail finalization accumulates segments and post-processes the full transcript exactly once on release rather than treating the first completed event as final.
- `streaming-voice-input-performance`: The realtime live-preview guarantee is delivered during speech (not only at finalization); the stop-with-tail flow accumulates segments before the single final.
- `recognition-connection-test`: The capability scan probes the batch endpoint with the batch model and the realtime endpoint with the realtime model, recording realtime support against the realtime model actually used in production.
- `voice-input-settings-diagnostics`: Persistent settings add a realtime model (developer-mode editable, defaulting to mirror the batch model); diagnostics surface the resolved realtime model.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs`: `realtime_session_update_json` (turn-detection config per model); realtime event parsing/diagnostics for multi-segment sessions; capability probe uses the realtime model for `probe_realtime`.
- `crates/nyvox-core`: settings (`realtime_model`), realtime contract/options types if segment metadata must be surfaced.
- `src-tauri/src/capture.rs`: realtime worker (`run_realtime_recognition`, `handle_realtime_event`, `PartialTranscriptCoalescer`) — per-segment item tracking, cumulative preview, accumulate-and-finalize-on-release.
- `src-tauri/src/lib.rs`: stop mirroring `model` into `realtime_model`; persist/resolve the realtime model; capability scan and diagnostics wiring.
- UI: a developer-mode realtime model field; no change to the default (non-developer) settings surface.
- Specs above. Realtime smoke test wording stays valid (it still appends/commits and checks committed+completed).
