# Tasks

## 1. Decouple realtime model from batch model

- [x] 1.1 Add `realtime_model: String` to `VoiceInputSettings` (empty = mirror batch model) in `crates/nyvox-core/src/settings/mod.rs`: Default, `SettingsFile` struct/`into_settings`/`to_json`/`from_json` with backward-compat default (missing key → empty), and `From` impl.
- [x] 1.2 Add a settings unit test asserting `realtime_model` round-trips and that an older `settings.json` without the key loads with an empty value.
- [x] 1.3 In `src-tauri/src/lib.rs`, stop hard-mirroring `model` into `realtime_model` in `build_engine_config`; pass the persisted `realtime_model` through (empty stays empty so the engine's `realtime_model → model` fallback applies).
- [x] 1.4 Expose `realtime_model` in `UiSettings` + `to_ui_settings`; add a `save_realtime_model` command (registered in the handler) that validates and persists it and invalidates the detected capability (so it is re-scanned against the new realtime model).
- [x] 1.5 UI: add a developer-mode-only Realtime model field in the Recognition section (`ui/src/lib/types.ts`, `ui/src/lib/api.ts`, `ui/src/settings/sections/RecognitionSection.tsx`) with a placeholder noting "留空 = 與辨識模型相同；可填 gpt-realtime-whisper 取得絲滑串流".

## 2. Engine: turn-detection streaming + multi-segment contract

- [x] 2.1 In `crates/nyvox-engine-openai/src/lib.rs`, change `realtime_session_update_json` to set `turn_detection` based on the resolved realtime model: `server_vad` (with explicit `silence_duration_ms`/`prefix_padding_ms`/`threshold`) for `gpt-4o(-mini)-transcribe`-style models; `null` (manual-commit continuous streaming) for `gpt-realtime-whisper`-style models.
- [x] 2.2 Update realtime event parsing/diagnostics so a session can observe multiple `input_audio_buffer.committed` / `…transcription.completed` segments; record `first_delta` once and keep per-session diagnostics coherent across segments.
- [x] 2.3 Point `probe_realtime` (and the smoke test path) at the resolved realtime model rather than the batch model; ensure the batch/SSE probe still uses the batch model.
- [x] 2.4 Update engine unit tests for multi-segment event flow and for `turn_detection` selection per realtime model; keep the existing committed+completed assertions valid.

## 3. Capture worker: accumulate segments, finalize on release

- [x] 3.1 In `src-tauri/src/capture.rs`, replace the single `committed_item` gate in `handle_realtime_event` with per-segment `current_item` tracking: establish the segment item from the first event carrying an id (committed or first delta); accept a delta when `item_id.is_none() || item_id == current_item`.
- [x] 3.2 Accumulate completed segment transcripts into a session accumulator with a CJK-aware join (no space between CJK, single space otherwise); on a segment `completed` during capture, fold into the accumulator and clear `current_item` without finalizing.
- [x] 3.3 Emit cumulative preview text (`accumulated + current segment deltas`) through `PartialTranscriptCoalescer` so the HUD shows the growing sentence rather than the latest chunk.
- [x] 3.4 On release, after the 1.2-second tail and the trailing manual commit, wait for the final segment's completed event, then call `handle_final_text` once with the full accumulated transcript; keep the `recognition_gen` generation guard on every terminal write.
- [x] 3.5 Reconcile failure/fallback paths (`fail_or_defer`, `on_realtime_failed`, batch fallback) with multi-segment accumulation so a mid-session failure preserves the already-accumulated text.
- [x] 3.6 Add/adjust capture unit tests: per-segment gate acceptance, accumulation + cumulative preview, single finalize on release, stale-generation drop.

## 4. Capability scan + diagnostics wiring

- [x] 4.1 In `test_recognition_connection`, build the batch probe options with the batch model and the realtime probe with the resolved realtime model; persist the classification against the endpoint + realtime model used.
- [x] 4.2 Surface the resolved realtime model in `UiDiagnostics` (developer-mode Provider card) so the scan result is legible.

## 5. Validation

- [x] 5.1 `cargo test` (core/engine/tauri) and `pnpm build` pass; no new clippy warnings.
- [ ] 5.2 On-device: with default `gpt-4o-mini-transcribe`, live preview appears while speaking (per-segment) and release inserts the full accumulated text exactly once.
- [ ] 5.3 On-device: setting the developer-mode realtime model to `gpt-realtime-whisper` streams continuously and no longer returns `ProviderIncompatible`; tune `silence_duration_ms` if segmentation feels too coarse.
