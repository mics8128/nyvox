## Context

Nyvox already normalizes captured microphone frames to 16 kHz mono i16 PCM before recognition. The next low-risk quality improvement is to clean that PCM locally before it reaches either the buffered recognition path or the realtime append path.

## Goals / Non-Goals

**Goals:**
- Remove DC offset from captured PCM.
- Attenuate very quiet floor noise while preserving speech-scale samples.
- Keep realtime capture non-blocking and deterministic.
- Apply the same cleanup semantics to buffered and realtime paths.

**Non-Goals:**
- No ML denoiser, spectral subtraction, RNNoise, or external DSP dependency.
- No user setting in this change.
- No raw-audio storage or provider-specific noise-reduction request parameter.

## Decisions

1. Implement cleanup in `nyvox-core::audio`.

   Rationale: the algorithm is platform-neutral and testable, and both Tauri capture paths can call the same function. Alternative considered: keep it in `src-tauri`, but that would make future platform reuse harder and would leave core tests less direct.

2. Use DC offset removal plus a soft RMS gate.

   Rationale: this is cheap enough for realtime capture and avoids hard muting. Alternative considered: a hard threshold gate, but that can clip quiet speech and produce unnatural dropouts.

3. Keep the algorithm always-on for now.

   Rationale: the implementation is intentionally conservative and has no settings migration cost. Alternative considered: add a user toggle immediately, but that broadens the UI/settings surface before there is evidence the basic cleanup needs per-user control.

## Risks / Trade-offs

- [Risk] Very quiet speech could be attenuated.
  Mitigation: use a soft minimum gain and unit tests that preserve loud/speech-scale samples.

- [Risk] Cleanup could add latency in the realtime path.
  Mitigation: keep the algorithm single-pass-ish over i16 samples with no allocation-heavy external dependency.

- [Risk] One always-on tuning may not fit every microphone.
  Mitigation: keep thresholds centralized so a later settings-backed control can reuse the same function boundary.
