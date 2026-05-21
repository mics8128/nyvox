## Why

Today's capture cleanup (`reduce_basic_noise_i16` in `crates/nyvox-core/src/audio.rs`) is intentionally minimal and **stateless per frame**: DC-offset removal + a fixed soft RMS gate (open ≈ -39 dBFS, floor ≈ -51 dBFS, min gain 0.18). That is safe but leaves three gaps the user wants closed, without spending much CPU:

- The gate threshold is fixed, so in a noisier room it under-cleans, and in a quiet room it can clip the start/end of soft speech. It also has no hysteresis/hold, so it can "eat" quiet words and inter-word gaps.
- There is no automatic gain: a quiet speaker stays quiet, which hurts recognition.
- The realtime path streams audio even during clear non-speech, sending bytes (and inviting provider input cost) for silence.

The goal: a **more capable but still cheap, time-domain** front-end that adapts to the room, boosts quiet speech, suppresses background, and avoids sending non-speech — while staying **balanced** so it does not cut the user off.

## What Changes

- **Adaptive noise floor + balanced gate.** Estimate the background noise level over time and set the gate relative to it (instead of a fixed threshold), with **hysteresis** (open higher, close lower) and a **hangover/hold** (~200–300 ms) so brief pauses and trailing words are not chopped. Keep a soft minimum gain (no hard muting), biased toward preserving speech.
- **Automatic gain for quiet speech (AGC).** When speech is well below a target level, boost gain toward the target up to a bounded maximum, smoothed (attack/release) with a limiter to prevent clipping. Gain applies only while the gate is open (never amplifies pure noise) and never exceeds the cap.
- **Do not stream non-speech (also saves cost).** On the realtime path, stop appending frames once the gate has been closed for the hangover period (sustained non-speech), and prepend a short pre-roll lead-in when speech resumes so onsets are not clipped. Brief intra-speech pauses keep streaming. Realtime transcription is billed by **audio duration processed** and continuously streamed silence still counts — the realtime worker currently appends every frame, so it pays for silence today; suppressing sustained non-speech cuts both bytes and billed duration. The batch path keeps the full utterance (trimming only leading/trailing silence) so nothing spoken is lost.
- All processing stays **O(n) time-domain per frame** (no FFT/spectral cost) and runs in one shared cleanup stage used by both the buffered and realtime paths. Tuning constants live behind a single named seam.

A stronger neural suppressor (RNNoise via the pure-Rust `nnnoiseless`) is evaluated as an **optional future tier** (it is cheap — ~60× realtime — but needs 48 kHz/10 ms framing, extra resampling, and a dependency); see design Open Questions. Not included in this change's core unless review favors it.

## Capabilities

### Modified Capabilities
- `audio-noise-reduction`: upgrade the cleanup from a fixed stateless gate to an adaptive, balanced, stateful front-end; add automatic gain for quiet speech; add not-streaming-non-speech on the realtime path. Keep determinism, the shared cleanup invariant, and privacy.

## Impact

- `crates/nyvox-core/src/audio.rs`: replace the stateless `reduce_basic_noise_i16` with a stateful `CaptureAudioCleaner` (noise-floor estimate, gate state + hangover, smoothed AGC gain, limiter); keep DC removal. Add unit tests for floor adaptation, hysteresis/hangover (speech not eaten), AGC cap/limiter, and noise-only gating.
- `src-tauri/src/capture.rs`: own one cleaner per session; feed buffered and realtime frames through it; on the realtime path, skip appending sustained non-speech (using gate state) while preserving pre-roll lead-in.
- `crates/nyvox-core/src/settings`: (optional) a named tuning seam / future "cleanup strength" setting; no new user-facing setting required for v1.
- Non-goals: FFT/spectral subtraction in the core; multi-band processing; a neural suppressor in v1 (kept as an evaluated option); changing recognition or VAD-based whole-segment silence handling beyond the realtime not-sending behavior.
