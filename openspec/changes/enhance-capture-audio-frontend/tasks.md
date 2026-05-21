## 1. Stateful cleanup core (nyvox-core)

- [ ] 1.1 Add `CaptureAudioCleaner` in `crates/nyvox-core/src/audio.rs` holding state: adaptive noise-floor estimate, gate open/closed + hangover counter, smoothed AGC gain. Keep per-frame DC removal.
- [ ] 1.2 Adaptive noise floor: track background level from per-frame RMS (fast down, slow up; only adapt while gate closed).
- [ ] 1.3 Balanced gate: open/close thresholds relative to floor (hysteresis) + hangover hold; soft min gain when closed (no hard mute), speech-biased.
- [ ] 1.4 AGC: boost toward target up to MAX_GAIN, gate-open only, attack/release smoothing, limiter to prevent clipping.
- [ ] 1.5 Put all tuning constants behind one named seam.
- [ ] 1.6 Unit tests: floor adaptation; hysteresis/hangover keeps speech after short pauses; AGC raises quiet speech but caps and never clips; noise-only not amplified.

## 2. Wire both capture paths (src-tauri)

- [ ] 2.1 Construct one `CaptureAudioCleaner` per session, owned by each processing thread (buffered worker + realtime worker), NOT the cpal callback (callback stays convert+`try_send` only); replace `reduce_basic_noise_i16` on both paths.
- [ ] 2.2 Realtime: skip appending sustained non-speech (gate closed past hangover); add a small ring buffer of the most recent ~pre-roll frames and prepend it on reopen so onsets aren't clipped (the realtime worker has no reopen/pre-roll path today); keep brief intra-speech pauses streaming.
- [ ] 2.3 Buffered/batch: preserve the whole utterance (trim only leading/trailing silence, never spoken words).

## 3. Validation

- [ ] 3.1 `cargo test --workspace`, `cargo clippy --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [ ] 3.2 Manual: quiet speaker is boosted and recognized; noisy room is cleaner; soft words and word-gaps are not eaten; no clipping/pumping; realtime does not send long silences.

## 4. Optional / pending decision

- [ ] 4.1 Decide (after review/Codex) whether to add an optional RNNoise (`nnnoiseless`) stronger-suppression tier, including the 48 kHz framing + resampling and dependency cost. Out of scope unless approved.
