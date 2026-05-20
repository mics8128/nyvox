# Tasks

## 1. Keep one model setting; scan endpoint modes independently

- [x] 1.1 Keep `VoiceInputSettings` user-facing model configuration to a single `model: String`; remove the persisted/user-editable `realtime_model` field from this change path while tolerating older settings JSON that still contains the key.
- [x] 1.2 Add/update settings tests asserting older `settings.json` with `realtime_model` still loads and that saved settings use the single model capability key.
- [x] 1.3 In `src-tauri/src/lib.rs`, build engine config so realtime receives the same saved `model` as batch/SSE.
- [x] 1.4 Remove `realtime_model` from `UiSettings`, remove the `save_realtime_model` command/handler, and persist capability against endpoint + single model.
- [x] 1.5 UI: keep only one Model field in the Recognition section; developer diagnostics may show the model used by realtime as read-only, but not as a second setting.

## 2. Engine: turn-detection streaming + multi-segment contract

- [x] 2.1 In `crates/nyvox-engine-openai/src/lib.rs`, change realtime session opening to try app-supported session shapes (`server_vad`, manual/null turn detection with low delay, manual/null turn detection) without inferring endpoint support from the model name.
- [x] 2.2 Update realtime event parsing/diagnostics so a session can observe multiple `input_audio_buffer.committed` / `…transcription.completed` segments; record `first_delta` once and keep per-session diagnostics coherent across segments.
- [x] 2.3 Point `probe_realtime` (and the smoke test path) at the same saved model as batch/SSE.
- [x] 2.4 Update engine unit tests for multi-segment event flow, model-agnostic realtime session shape, and committed+completed assertions.

## 3. Capture worker: accumulate segments, finalize on release

- [x] 3.1 In `src-tauri/src/capture.rs`, replace the single `committed_item` gate in `handle_realtime_event` with per-segment `current_item` tracking: establish the segment item from the first event carrying an id (committed or first delta); accept a delta when `item_id.is_none() || item_id == current_item`.
- [x] 3.2 Accumulate completed segment transcripts into a session accumulator with a CJK-aware join (no space between CJK, single space otherwise); on a segment `completed` during capture, fold into the accumulator and clear `current_item` without finalizing.
- [x] 3.3 Emit cumulative preview text (`accumulated + current segment deltas`) through `PartialTranscriptCoalescer` so the HUD shows the growing sentence rather than the latest chunk.
- [x] 3.4 On release, after the 1.2-second tail and the trailing manual commit, wait for the final segment's completed event, then call `handle_final_text` once with the full accumulated transcript; keep the `recognition_gen` generation guard on every terminal write.
- [x] 3.5 Reconcile failure/fallback paths (`fail_or_defer`, `on_realtime_failed`, batch fallback) with multi-segment accumulation so a mid-session failure preserves the already-accumulated text.
- [x] 3.6 Add/adjust capture unit tests: per-segment gate acceptance, accumulation + cumulative preview, single finalize on release, stale-generation drop.

## 4. Capability scan + diagnostics wiring

- [x] 4.1 In `test_recognition_connection`, probe batch, SSE, and realtime independently with the single saved model; persist the highest successful classification against endpoint + model.
- [x] 4.3 Probe SSE independently from the non-streaming batch result, and probe all app-supported realtime URL/session shapes before declaring realtime unavailable.
- [x] 4.2 Surface the model used in `UiDiagnostics` (developer-mode Provider card) so the scan result is legible without introducing a second model setting.

## 5. Validation

- [x] 5.1 `cargo test` (core/engine/tauri) and `pnpm build` pass; no new clippy warnings.
- [ ] 5.2 On-device: with default `gpt-4o-mini-transcribe`, live preview appears while speaking (per-segment) and release inserts the full accumulated text exactly once.
- [x] 5.3 On-device: setting the single model to any provider-accepted model/alias classifies to the highest passing mode instead of returning scan-blocking `ProviderIncompatible`; tune `silence_duration_ms` if segmentation feels too coarse.
