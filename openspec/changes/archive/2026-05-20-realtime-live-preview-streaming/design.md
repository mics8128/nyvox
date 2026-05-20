## Context

The HUD already renders a live preview surface (`view.partial`), the realtime worker already polls events after every appended frame, and the engine passes transcript deltas through with their `item_id`. Yet on a `realtime`-classified endpoint the user sees no during-speech text.

Verified facts:
- `crates/nyvox-engine-openai/src/lib.rs:1144` opens the session with `"turn_detection": null`.
- `src-tauri/src/capture.rs` sends a single `input_audio_buffer.commit` only when the user releases (the `RealtimeCaptureCommand::Commit` arm), after the fixed 1.2-second tail.
- Realtime transcription providers may emit deltas only after a committed segment. If Nyvox performs one end-of-session commit, every delta can arrive in a burst at finalization and be immediately superseded by the final insert.
- `src-tauri/src/capture.rs:527` drops any delta whose `item_id` does not equal `committed_item`, which is `None` until the manual commit — so even streamed deltas would be discarded during capture.
- `probe_capabilities` fails the whole scan when the multipart batch probe returns `ProviderIncompatible`, before realtime can be evaluated for the same configured model. This is wrong for endpoint capability detection: a model may be valid on realtime even when another endpoint shape rejects it.

Constraint: push-to-talk semantics must be preserved — the key release is the only moment that finalizes and inserts text; mid-utterance pauses must not insert.

## Goals / Non-Goals

**Goals:**
- Show recognized text in the HUD while the user is still speaking on the realtime path.
- Keep the single configured model as the source of truth (no forced model/cost change), delivering per-segment live preview when the endpoint accepts the realtime protocol shape.
- Let the realtime probe determine realtime support even when batch/SSE probes fail.
- Preserve exactly-once finalization and the single-terminal-outcome guard (`recognition_gen`).

**Non-Goals:**
- Changing the batch or SSE paths (their post-release progressive reveal is already correct).
- Exposing turn-detection tuning, VAD thresholds, or the `delay` latency knob as user settings.
- Guaranteeing token-by-token smoothness; per-segment granularity is acceptable when that is what the provider emits.
- Local/offline transcription.

## Decisions

### D1: Probe app-supported realtime session shapes
Open the realtime session by trying the app-supported transcription protocol shapes in priority order:
- server VAD append/commit (`turn_detection: {type: "server_vad", silence_duration_ms, prefix_padding_ms, threshold}`), which lets providers commit detected speech segments during a push-to-talk hold.
- manual/null turn detection with realtime-native low-delay transcription fields.
- manual/null turn detection without optional transcription fields.

The selection is not keyed off model names. Nyvox sends the one configured model through each realtime shape it supports and treats endpoint acceptance/rejection as the source of truth. Runtime opens sessions with the same ordered negotiation, so the path that passed the probe is the same class of path production can use.

*Alternatives considered:* Keep `turn_detection: null` and rely on periodic manual commits every N seconds — rejected: fragments accuracy and invents a client-side behavior outside the provider protocol shape Nyvox is trying to validate.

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

### D5: Keep one user model; scan endpoint modes independently
Do not introduce a second user-facing realtime model. The saved `model` is the single model the user chose. Capability scan tries each supported endpoint mode with that same model:
- multipart batch `/audio/transcriptions`
- multipart SSE (`stream=true`)
- realtime WebSocket append/commit, trying the app-supported realtime URL/session shapes in priority order

A failed batch, SSE, or realtime probe is recorded as a warning if another path succeeds. The scan only returns an error when no path succeeds. This is why a model rejected by the multipart endpoint previously produced scan-blocking `ProviderIncompatible` — the scan stopped at the multipart endpoint instead of continuing to the remaining modes.

*Alternatives considered:* adding a developer-mode realtime model field — rejected after implementation feedback. It makes users manage provider endpoint/model matrices and creates two sources of truth for recognition behavior.

### D6: Capability classification is highest passing path
`probe_capabilities` records the highest passing mode for the configured endpoint/model. Realtime passing wins even when batch or SSE fails; SSE wins over batch when realtime fails. Individual probe failures remain visible as warnings, but they do not block a successful classification from another mode.

## Risks / Trade-offs

- [Server VAD cuts mid-sentence on a natural pause, creating an extra segment boundary] → Acceptable: segments are concatenated and inserted once on release; tune `silence_duration_ms` (e.g. ~500 ms) so short pauses do not over-segment. Boundary only affects preview chunking and the join heuristic, not correctness.
- [Segment join heuristic produces wrong spacing for zh/en mixed text] → Use a conservative join (no space between CJK, single space otherwise) and rely on existing post-processing; final text is post-processed once.
- [VAD auto-commit races the manual release commit, yielding a stray trailing segment] → The worker waits for the `completed` matching the release-time manual commit's item before finalizing; later/stale events are dropped by the `recognition_gen` guard and item correlation.
- [Different provider models/aliases have different latency/accuracy behavior] → The user explicitly chooses one model; scan reports which endpoint modes accept it instead of inferring support from the name.
- [Delta granularity (continuous vs per-pause) varies across providers/models] → Design is granularity-agnostic: D2/D3 handle one-shot-per-segment and continuous deltas identically; on-device verification confirms the felt smoothness.
- [Existing realtime smoke test / probe assumed a single committed item] → Update them to tolerate multiple segments while still asserting committed+completed evidence.

## Migration Plan

- Remove the user-facing realtime model setting from this change path. Older `settings.json` files may contain `realtime_model`; loading ignores it and saving drops it.
- Behavior change is limited to the realtime path and capability scan; batch/SSE recognition behavior is unchanged when those probes pass.
- Rollback: revert the change; re-disabling turn detection restores the old (no-preview) realtime flow.
- On-device verification gates archival (consistent with prior changes): live preview appears during speech; release inserts the full accumulated text once; a model accepted by any supported endpoint mode classifies to the highest passing mode instead of failing early with `ProviderIncompatible`.

## Open Questions

- Default `silence_duration_ms` / `threshold` for server VAD that balances responsiveness against over-segmentation for dictation — start at provider defaults, tune during on-device verification.
- Exact diagnostic wording for failed-but-nonblocking probes; warnings must be clear without implying the whole scan failed when realtime passed.
