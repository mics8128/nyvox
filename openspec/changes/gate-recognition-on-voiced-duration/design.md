## Context

`finish_recording` in `src-tauri/src/capture.rs` decided speech-vs-silence by calling `EnergyVoiceActivityDetector::detect` on `current_segment()` — the buffered audio. Two problems:

1. **It read the cleaned buffer.** The buffer is filled *after* `CaptureAudioCleaner::process_frame` (DC removal + adaptive gate + AGC + limiter). AGC boosts quiet audio while the gate is open; after a transient the gate stays open through its ~250 ms hangover, during which room tone is boosted toward the AGC target (≈ −22 dBFS), so the cleaned signal can read as sustained "voiced" energy the raw mic never produced.
2. **The decision was a single loudest window.** `detect` classified the take as speech if the loudest ~30 ms window cleared the threshold and the whole recording was ≥ the minimum duration. A single transient window therefore passed.

Together these send near-silent/transient-only takes to the recognizer, which echoes the configured prompt back as the transcript.

## Goals / Non-Goals

**Goals:** decide speech on the raw (pre-gain) signal; require sustained voiced content so transients don't pass; keep ignoring leading/trailing silence and pauses so quiet/sparse speech still recognizes; keep the upload audio cleaned.

**Non-Goals:** retuning the energy threshold (−45 dBFS) or minimum duration (200 ms); spectral/neural VAD; changing the realtime non-speech streaming suppression; changing what is uploaded once a take counts as speech.

## Decisions

1. **Raw-fed incremental gate (`VoicedDurationGate`).**
   A small stateful gate in `nyvox-core::vad` is fed each raw frame during capture (in `on_frame`, before `process_frame`). It buffers a sub-window remainder (`carry`) so it windows the stream continuously at the fixed analysis window (480 samples ≈ 30 ms at 16 kHz) regardless of the (variable) cpal frame size, counts windows whose RMS ≥ threshold, and exposes `voiced_duration()` / `is_speech()`. It reuses the existing `EnergyVadConfig` (threshold −45 dBFS, min speech 200 ms).

2. **Decision = sustained voiced duration ≥ min_speech_duration.**
   `is_speech` is true once the accumulated voiced-window duration reaches the minimum. A lone transient (one or two windows ≈ 30–60 ms) is far below 200 ms and is rejected; quiet/sparse speech scattered through silence still accumulates enough voiced windows because only voiced windows are counted (silence does not dilute).

3. **Raw, not cleaned.**
   The gate is fed the canonical frame *before* the cleaner mutates it, so AGC/gate gain never affects the decision. The cleaned buffer is still what is uploaded for recognition — only the speech/silence verdict moves to the raw signal.

4. **Keep `EnergyVoiceActivityDetector::detect`** as a whole-segment utility/API (still used in tests and available to callers); the capture worker simply no longer uses it for the finalize decision. Its `detect` is also updated to use voiced-duration semantics so the two agree.

## Risks / Trade-offs

- **Dropping a genuine very short word** (< ~200 ms of voicing): possible but unlikely for dictation, which is phrase/sentence length; the threshold stays a single named config so it can be lowered if reports surface.
- **Frame-boundary windowing**: handled by the `carry` remainder so windows are continuous; a final sub-window remnant (< 30 ms) is ignored (negligible).
- **Two VAD entry points** (`detect` and `VoicedDurationGate`): kept consistent by sharing `EnergyVadConfig` and the voiced-duration rule; documented.

## Migration Plan

1. Add `VoicedDurationGate` + tests in `nyvox-core::vad`; update `detect` to voiced-duration semantics and its tests.
2. Wire the gate into `capture.rs` (field, per-session reset, raw-frame feed in `on_frame`, finalize decision); drop the `detect` call there.
3. Validate: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --dir ui build`, `openspec validate --all --strict`.
4. Manual: a near-silent take and a single click/bump do NOT produce a transcript (no prompt echo); normal speech, including quiet and sparse speech, still transcribes.

Rollback: revert `capture.rs` to the `detect`-on-segment call; the gate is additive in `nyvox-core`.
