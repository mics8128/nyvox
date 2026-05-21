## Context

`crates/nyvox-core/src/audio.rs::reduce_basic_noise_i16` runs on every captured frame in both paths (`src-tauri/src/capture.rs` on_frame for buffered; the realtime worker before append). It is stateless: DC removal + fixed soft RMS gate (`GATE_OPEN_RMS 360 ≈ -39 dBFS`, `GATE_FLOOR_RMS 90 ≈ -51 dBFS`, `MIN_GAIN 0.18`). There is an `EnergyVoiceActivityDetector` (`vad.rs`, ≈ -45 dBFS) used only for whole-segment silence gating and pre/post-roll (`pre_roll 200 ms`, `post_roll 300 ms`). Canonical PCM is 16 kHz mono i16 (24 kHz for realtime).

The user wants: stronger but cheap noise handling, AGC for quiet speech, and not sending non-speech — **balanced** so speech is never cut off.

## Goals / Non-Goals

**Goals:** adaptive, room-aware cleanup; quiet-speech AGC with a hard cap + limiter; realtime non-speech suppression with pre-roll lead-in; all O(n) time-domain; shared by both paths; speech-preserving bias; deterministic + privacy-preserving.

**Non-Goals:** FFT/spectral subtraction or multi-band in core; a neural suppressor in v1 (evaluated separately); replacing the VAD or the session silence-only outcome; per-app tuning UI.

## Decisions

1. **Stateful `CaptureAudioCleaner` replaces the stateless function.**
   One instance per session (state: noise-floor estimate, gate open/closed + hangover counter, smoothed AGC gain). Both paths construct and feed it; this preserves the "same cleanup on both paths" invariant. DC removal stays per frame.

2. **Adaptive noise floor (cheap).**
   Track a slow estimate of background level from per-frame RMS: fast to follow downward (new quiet floor) and slow to rise, so it estimates noise, not speech. **Only adapt the floor while the gate is closed** (so sustained speech is never learned as floor), and keep an **absolute minimum open threshold near -50 dBFS** so a dead-silent room can't drop the floor so low that faint room tone re-opens the gate. Suggested rates (per ~20–30 ms frame): downward/quiet ≈ 0.15–0.25, upward/noisier ≈ 0.005–0.02. The gate and AGC reference this floor instead of fixed dBFS.

3. **Balanced gate: hysteresis + hangover.**
   Open threshold = floor + **9 dB**; close threshold = floor + **4 dB** (lower → hysteresis). Once open, stay open through a **250 ms hangover** (sits between the existing 200 ms pre-roll and 300 ms post-roll) so word gaps and trailing speech are not eaten; resume closed-state floor learning only after the hangover. When closed, attenuate to a soft min gain (not hard mute). Bias every threshold/timing toward keeping speech.

4. **AGC for quiet speech, capped + limited.**
   Target RMS ≈ **-22 dBFS**. Gain = clamp(target/current, 1.0, MAX_GAIN ≈ **+15 dB**) — clarity over loudness — applied only while the gate is open (never boosts pure noise), smoothed with attack/release to avoid pumping, followed by a limiter with a **-1 dBFS** ceiling (scale down if a peak would exceed it). Quiet speakers get boosted; loud speech is left alone and never clipped.

5. **Realtime: do not append sustained non-speech (also a cost win).**
   Use the gate state: once closed for the hangover period, stop appending frames to the realtime stream; when the gate reopens, append a short **pre-roll lead-in** first so the onset is intact, then resume. Brief intra-speech pauses (< hangover) keep streaming. **Cost note:** Realtime transcription is billed by audio **duration processed**, and the docs warn that continuously streamed silence still counts — the current realtime worker appends every cleaned frame immediately (`capture.rs:458–480`), so it is paying for silence today; not sending sustained non-speech reduces both bytes and billed duration. Implementation detail (Codex): the realtime worker currently has no reopen/pre-roll path, so add a small ring buffer of the most recent ~pre-roll frames to prepend on reopen, or capture cannot avoid clipping the first words after a skip. The buffered/batch path keeps the whole utterance (trim only leading/trailing silence) so nothing spoken is lost.

6. **Tuning seam.**
   Keep all constants (margins, hangover, target, max gain, limiter ceiling, min open threshold, floor adaptation rates) named in one place for future configurability; optionally a later "cleanup strength" setting. No new user setting required for v1.

7. **Threading: the cleaner lives on the processing thread, not the cpal callback (Codex).**
   The cpal input callback only converts samples and `try_send`s frames (`capture.rs:1440–1455`); the buffered worker and the realtime worker are separate threads (`capture.rs:965–988`, `capture.rs:370–384`). Each owns its own `CaptureAudioCleaner` (one per session per processing thread), so there are no locks or shared mutable state on the audio path and no callback-thread DSP cost.

## Risks / Trade-offs

- **Eating speech** is the main risk → mitigated by hysteresis + hangover + soft min gain + speech-biased margins; add tests that assert speech frames survive after short pauses.
- **AGC pumping / clipping** → smoothing + hard cap + limiter; test loud input is not over-amplified and never clips.
- **Adaptive floor mis-tracking** (e.g. treating sustained speech as floor) → slow upward adaptation + only adapt floor when the gate is closed.
- **Realtime onset clipping** from not-sending → always prepend pre-roll on reopen; conservative hangover.
- **Stateless→stateful** change touches both paths → keep the cleaner construction in one place; cover with unit tests.

## Migration Plan

1. Implement `CaptureAudioCleaner` (floor, gate+hangover, AGC+limiter) with unit tests in nyvox-core.
2. Swap both paths to the stateful cleaner (one per session).
3. Add realtime non-speech suppression with pre-roll lead-in.
4. Validate: `cargo test --workspace`, `cargo clippy`, `pnpm --dir ui build`, `openspec validate --all --strict`; manual checks (quiet speaker boosted; noisy room cleaner; soft words/word-gaps not cut; no clipping).

Rollback: revert to `reduce_basic_noise_i16`; the cleaner is isolated in audio.rs + its construction sites.

## Open Questions (for review / Codex)

- **Adopt RNNoise (`nnnoiseless`) now or later?** It is high-quality and cheap (~60× realtime), but needs 48 kHz / 10 ms framing → run before downsampling (device → 48 k → suppress → 16/24 k), adds a dependency and a resample stage. Is the quality gain worth the extra resampling + dep vs. the time-domain chain above for a dictation front-end?
- Should noise-only suppression also reduce **batch** upload size (trim internal silence) or only leading/trailing, to avoid risking dropped words?
- Target AGC level and MAX_GAIN: confirm values that help recognition without amplifying room tone.
