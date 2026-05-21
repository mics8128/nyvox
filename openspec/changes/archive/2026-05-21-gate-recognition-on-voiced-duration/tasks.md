## 1. Raw-fed voiced-duration gate (nyvox-core)

- [x] 1.1 Add `VoicedDurationGate` in `crates/nyvox-core/src/vad.rs`: incremental, fed raw frames, fixed analysis window with a carry-over remainder, counting voiced windows and exposing `voiced_duration()` / `is_speech()`; reuse `EnergyVadConfig` (threshold + min speech duration). Add `reset()`.
- [x] 1.2 Update `EnergyVoiceActivityDetector::detect` to voiced-duration semantics (sustained voiced windows, not a single loudest window) so the whole-segment utility agrees with the gate.
- [x] 1.3 Unit tests: gate rejects a short transient fed in irregular chunks; gate accepts sustained speech split across odd-sized frames; reset clears accumulation; detect rejects a lone loud transient and accepts sparse-but-sufficient voiced speech.

## 2. Wire into capture (src-tauri)

- [x] 2.1 Give the capture `Worker` a `VoicedDurationGate` (canonical 16 kHz); reset it per session in `begin_recording`.
- [x] 2.2 In `on_frame`, feed each RAW frame to the gate before `CaptureAudioCleaner::process_frame` runs (so the decision uses pre-gain energy); keep buffering the cleaned audio for upload.
- [x] 2.3 In `finish_recording`, replace the `detect`-on-cleaned-segment decision with `voiced_gate.is_speech()`; keep the silence-only short-circuit (cancel realtime / complete silence-only) and the speech path unchanged otherwise.

## 3. Validation

- [x] 3.1 `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [x] 3.2 Manual: a near-silent take and a single click/bump produce NO transcript (no prompt echo); normal speech — including quiet and sparse speech — still transcribes correctly. Confirmed by the user.
