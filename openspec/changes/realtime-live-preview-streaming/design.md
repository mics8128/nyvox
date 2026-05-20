## Context

The HUD already renders a live preview surface (`view.partial`), the realtime worker already polls events after every appended frame, and the engine passes transcript deltas through with their `item_id`. Yet on a `realtime`-classified endpoint the user sees no during-speech text.

Verified facts:
- `crates/nyvox-engine-openai/src/lib.rs:1144` opens the session with `"turn_detection": null`.
- `src-tauri/src/capture.rs` sends a single `input_audio_buffer.commit` only when the user releases (the `RealtimeCaptureCommand::Commit` arm), after the fixed 1.2-second tail.
- `gpt-4o-transcribe` / `gpt-4o-mini-transcribe` transcribe the buffer **on commit**; one end-of-session commit therefore yields all deltas at once at finalization. (`gpt-realtime-whisper` streams continuously, but is a different model.)
- `src-tauri/src/capture.rs:527` drops any delta whose `item_id` does not equal `committed_item`, which is `None` until the manual commit — so even streamed deltas would be discarded during capture.
- `crates/nyvox-engine-openai/src/lib.rs:99-103` resolves the realtime model as `realtime_model → options.model → model`, and `src-tauri/src/lib.rs:782` sets `realtime_model: Some(settings.model.clone())`. The single `model` field also feeds the HTTP `/audio/transcriptions` probe (`lib.rs:353`), so putting a realtime-only model (`gpt-realtime-whisper`) in `model` fails that probe with `ProviderIncompatible`.

Constraint: push-to-talk semantics must be preserved — the key release is the only moment that finalizes and inserts text; mid-utterance pauses must not insert.

## Goals / Non-Goals

**Goals:**
- Show recognized text in the HUD while the user is still speaking on the realtime path.
- Keep `gpt-4o-mini-transcribe` working as the default (no forced model/cost change), delivering per-segment live preview via server VAD.
- Make a realtime-only streaming model (`gpt-realtime-whisper`) usable without breaking the batch/SSE capability probe.
- Preserve exactly-once finalization and the single-terminal-outcome guard (`recognition_gen`).

**Non-Goals:**
- Changing the batch or SSE paths (their post-release progressive reveal is already correct).
- Exposing turn-detection tuning, VAD thresholds, or the `delay` latency knob as user settings.
- Guaranteeing token-by-token smoothness on `gpt-4o-*-transcribe` (per-segment granularity is acceptable; whisper is the opt-in for smoothness).
- Local/offline transcription.

## Decisions

### D1: Enable provider turn detection so deltas stream during capture
Open the realtime session with turn detection driven by the resolved realtime model:
- `gpt-4o-transcribe` / `gpt-4o-mini-transcribe` → `turn_detection: {type: "server_vad", silence_duration_ms, prefix_padding_ms, threshold}`. Server VAD auto-commits each detected speech segment, so each phrase is transcribed and its deltas/completed arrive at the pause — visible live preview during natural dictation.
- `gpt-realtime-whisper` → keep `turn_detection: null` (manual commit); the model streams deltas continuously as audio is appended.

The selection lives in `realtime_session_update_json` keyed off the realtime model.

*Alternatives considered:* (a) Keep `turn_detection: null` for all models and rely on periodic manual commits every N seconds — rejected: fragments accuracy and is a hack the provider does not endorse. (b) Always `server_vad` including for whisper — rejected: whisper's documented mode is manual commit and continuous streaming; mixing risks premature segment cuts.

### D2: Establish the segment item from the first event, not the manual commit
Track `current_item: Option<String>`. Set it on the first event that carries an item id for a segment (`input_audio_buffer.committed` from VAD, or the first `…transcription.delta`). Accept a delta when `item_id.is_none() || item_id == current_item`. On a segment `completed`, fold its transcript into the accumulator and clear `current_item` so the next segment can establish its own. This replaces the single-`committed_item` gate at `capture.rs:527`.

### D3: Runtime owns cross-segment accumulation; finalize once on release
The engine stays a thin event source (it emits per-segment delta/completed with item ids and sequence). The capture worker maintains:
- `accumulated: String` — concatenation of completed segment transcripts (joined with a space/heuristic separator).
- current segment live text from coalesced deltas.
- HUD preview = `accumulated + current segment text` (cumulative), emitted through the existing `PartialTranscriptCoalescer` at the bounded cadence.

Finalization: a `completed` event while still recording (VAD segment boundary) → append to `accumulated`, keep the preview, **do not insert**. On release the worker appends the 1.2-second tail, sends a manual `input_audio_buffer.commit` to flush the trailing buffer, waits for that final segment's `completed`, appends it, then calls `handle_final_text(accumulated)` exactly once. The `recognition_gen` generation check still guards every terminal write.

*Alternatives considered:* engine-side accumulation — rejected: the engine contract is per-turn/per-event and the runtime already owns HUD/insertion and the generation guard; keeping accumulation in the worker avoids leaking session lifecycle into the engine.

### D4: HUD preview emits cumulative text, not delta chunks
Today the realtime `Delta.text` is the incremental chunk and `HudRoot` replaces `partial` wholesale, so the HUD would only ever show the latest fragment. The worker will accumulate delta chunks into the current-segment string and emit the cumulative preview, so `HudRoot`'s replace semantics render the growing sentence. No HUD/React change required.

### D5: Decouple the realtime model from the batch model
Add `realtime_model: String` to settings (empty = mirror `model`). Resolution: `realtime_model (if non-empty) → model`. Stop hard-mirroring in `src-tauri/src/lib.rs`. The realtime model is developer-mode editable; the default surface is unchanged. Capability scan: batch/SSE probe uses `model` against `/audio/transcriptions`; `probe_realtime` uses the resolved realtime model against `/v1/realtime`. This is why `gpt-realtime-whisper` previously produced `ProviderIncompatible` — it was being sent to the multipart endpoint.

*Alternatives considered:* auto-pick the realtime model from capability detection (use whisper if available) — deferred: adds probe complexity and a silent model swap; an explicit developer-mode field is clearer and keeps the default behavior identical.

### D6: Capability classification stays the ladder; realtime probed with the realtime model
`probe_capabilities` keeps batch → SSE → realtime ordering, but `probe_realtime` opens the session with the realtime model. An endpoint may support `gpt-4o-mini-transcribe` realtime but not `gpt-realtime-whisper`; the scan records realtime support for the model that will actually run, so the persisted `detected_capability` stays truthful.

## Risks / Trade-offs

- [Server VAD cuts mid-sentence on a natural pause, creating an extra segment boundary] → Acceptable: segments are concatenated and inserted once on release; tune `silence_duration_ms` (e.g. ~500 ms) so short pauses do not over-segment. Boundary only affects preview chunking and the join heuristic, not correctness.
- [Segment join heuristic produces wrong spacing for zh/en mixed text] → Use a conservative join (no space between CJK, single space otherwise) and rely on existing post-processing; final text is post-processed once.
- [VAD auto-commit races the manual release commit, yielding a stray trailing segment] → The worker waits for the `completed` matching the release-time manual commit's item before finalizing; later/stale events are dropped by the `recognition_gen` guard and item correlation.
- [`gpt-realtime-whisper` final accuracy on mixed zh-en differs from `gpt-4o-mini-transcribe`] → Whisper stays opt-in (developer mode); default keeps `gpt-4o-mini-transcribe` with server VAD.
- [Exact `gpt-4o-mini-transcribe` + server_vad delta granularity (continuous vs per-pause) varies across sources] → Design is granularity-agnostic: D2/D3 handle one-shot-per-segment and continuous deltas identically; on-device verification confirms the felt smoothness.
- [Existing realtime smoke test / probe assumed a single committed item] → Update them to tolerate multiple segments while still asserting committed+completed evidence.

## Migration Plan

- Additive settings field (`realtime_model`, default empty → mirrors `model`); hand-rolled JSON stays backward compatible with older `settings.json`.
- No data migration. Behavior change is limited to the realtime path; batch/SSE unchanged.
- Rollback: revert the change; `realtime_model` empty already reproduces the prior mirror behavior, and re-disabling turn detection restores the old (no-preview) realtime flow.
- On-device verification gates archival (consistent with prior changes): live preview appears during speech; release inserts the full accumulated text once; switching the developer-mode realtime model to `gpt-realtime-whisper` streams continuously without `ProviderIncompatible`.

## Open Questions

- Default `silence_duration_ms` / `threshold` for server VAD that balances responsiveness against over-segmentation for dictation — start at provider defaults, tune during on-device verification.
- Whether to surface the resolved realtime model read-only in the default diagnostics or keep it developer-mode only (leaning developer-mode only, per the settings-slimming direction).
