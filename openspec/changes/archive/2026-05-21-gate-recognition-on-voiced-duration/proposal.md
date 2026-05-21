## Why

The silence short-circuit (`voice-capture-session` → "Silence-only short-circuit") decides speech-vs-silence on **the single loudest analysis window** of the captured segment. In practice this lets a brief non-speech transient — a click, bump, lip-smack, or breath — through: one loud ~30 ms window in an otherwise near-silent take is enough to be classed as "speech", sent to the recognizer, and (because a prompt is configured) come back as the **prompt echoed verbatim** as the transcript.

The recently added capture-time AGC (`audio-noise-reduction`) makes this worse: while the cleaner's gate is open (including its hangover after a transient) AGC boosts quiet room tone toward the target level, so the **cleaned** signal the decision was reading can show sustained "voiced" energy that the raw microphone input never had. The user's own diagnosis: the volume threshold was never really passed, yet the take was still sent.

## What Changes

- **Decide on the RAW captured energy, not the cleaned/AGC'd signal.** The speech/silence decision is computed from the microphone frames before the cleaner applies any gain, so AGC can never turn non-speech into "speech".
- **Require sustained voiced duration, not a single window.** Sum the duration of analysis windows whose energy clears the threshold and require it to reach the configured minimum speech duration. A lone loud window (a transient) no longer qualifies; quiet or sparse speech with enough total voiced content still does. Leading/trailing silence and pauses are still ignored (only voiced windows count), so genuine quiet speech is not discarded.
- Net effect: near-silent or transient-only takes are not sent to the recognizer, so the prompt is never echoed back; real speech is unaffected.

## Capabilities

### Modified Capabilities
- `voice-capture-session`: change the silence short-circuit decision from "loudest single analysis window on the captured signal" to "sustained voiced duration measured on the raw (pre-gain) signal", so transient-only / near-silent takes short-circuit as silence while quiet or sparse speech is still recognized.

## Impact

- `crates/nyvox-core/src/vad.rs`: add `VoicedDurationGate` (incremental, raw-frame-fed, fixed-window with carry-over) that reports speech once accumulated voiced duration reaches `min_speech_duration`; keep the existing energy threshold + min-duration config.
- `src-tauri/src/capture.rs`: feed each raw frame (before the cleaner runs) to the gate; reset it per session; replace the finalize-time `EnergyVoiceActivityDetector::detect` call with the gate's decision. The cleaned buffer is still what gets uploaded — only the speech/silence decision moves to the raw signal.
- Non-goals: changing the energy threshold or minimum-duration values; spectral/neural voice detection; changing what audio is uploaded once a take is judged to be speech.
