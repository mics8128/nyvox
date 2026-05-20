## Why

The realtime path never shows live, during-speech transcript preview, even though the HUD is built to render it and the endpoint is classified `realtime`. Two defects combine:

1. **No streaming is triggered during speech.** The realtime session is opened with `turn_detection: null` and the runtime sends a single manual `input_audio_buffer.commit` only on key release. Providers that transcribe committed input segments can therefore emit every delta in a burst at finalization, immediately before the final insert supersedes the preview.
2. **During-capture deltas would be dropped anyway.** The worker keeps only deltas whose `item_id` equals the manually-committed item, but during capture there is no committed item yet, so any streamed delta is discarded.

Separately, the capability scan incorrectly treats a failed multipart `/audio/transcriptions` probe as a failure for the entire endpoint/model before the realtime probe can decide whether the same configured model works on `/v1/realtime`. This makes realtime-capable models fail with `ProviderIncompatible` when one endpoint shape is treated as authoritative.

We will make the realtime path stream transcript deltas during capture (server VAD producing per-segment deltas with the existing transcribe models), accumulate the segments of one push-to-talk hold and insert exactly once on release, and make the capability scan probe all supported endpoint modes for the one configured model.

## What Changes

- Open realtime transcription sessions by trying the app-supported session shapes (server VAD append/commit first, then manual/null turn-detection variants used by realtime-native transcription models). The scan does not infer endpoint support from model names; it sends the configured model to each supported mode/shape and lets the endpoint accept or reject it.
- Accept during-capture deltas: establish the current segment's item identifier from the first transcription event of that segment (delta or buffer-committed), not only from a manual commit acknowledgement, so streamed deltas reach the HUD while recording.
- Accumulate multiple segments within one push-to-talk hold: completed segments append to an accumulated transcript; the in-flight segment's coalesced deltas extend the live preview. The HUD shows cumulative text (accumulated segments + current segment), not just the latest delta chunk.
- Finalize exactly once on release: after the fixed 1.2-second tail, flush the trailing audio (manual commit of the remaining buffer), wait for the final segment's completed event, then post-process and insert the full accumulated transcript a single time. Intermediate segment-completed events never trigger insertion.
- Keep a single configured recognition `model`. The capability scan tries batch, SSE, and realtime independently with that model and records the highest mode that actually passes; a failed probe becomes a warning if another mode passes.
- Preserve capability gating and the single-terminal-outcome guard; batch/SSE paths and their post-release progressive reveal are unchanged.

## Capabilities

### New Capabilities
<!-- None. This refines existing realtime behavior and the model configuration seam. -->

### Modified Capabilities
- `speech-recognition-engine`: Realtime contract switches from a single manual turn boundary to provider turn-detection streaming; the current segment item is established from the first transcription event; multiple segments per session are permitted; realtime uses the single configured model.
- `voice-recognition-runtime`: Streaming partials feed the HUD during capture (cumulative across segments); stop/tail finalization accumulates segments and post-processes the full transcript exactly once on release rather than treating the first completed event as final.
- `streaming-voice-input-performance`: The realtime live-preview guarantee is delivered during speech (not only at finalization); the stop-with-tail flow accumulates segments before the single final.
- `recognition-connection-test`: The capability scan probes batch, SSE, and realtime independently with the configured model, recording the highest successful path instead of failing early on the first incompatible endpoint shape.
- `voice-input-settings-diagnostics`: Persistent settings keep one model field; diagnostics may show the model used by the realtime path, but it is not a separate user setting.

## Impact

- `crates/nyvox-engine-openai/src/lib.rs`: `realtime_session_update_json` (turn-detection config per model); realtime event parsing/diagnostics for multi-segment sessions; capability probe no longer fails early when batch fails.
- `crates/nyvox-core`: realtime contract/options types if segment metadata must be surfaced.
- `src-tauri/src/capture.rs`: realtime worker (`run_realtime_recognition`, `handle_realtime_event`, `PartialTranscriptCoalescer`) — per-segment item tracking, cumulative preview, accumulate-and-finalize-on-release.
- `src-tauri/src/lib.rs`: pass the single saved model into both batch/SSE and realtime probes; persist capability against endpoint + model.
- UI: keep a single model setting.
- Specs above. Realtime smoke test wording stays valid (it still appends/commits and checks committed+completed).
