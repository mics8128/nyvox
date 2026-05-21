# audio-noise-reduction Specification

## Purpose
Defines the local microphone cleanup stage that prepares captured PCM for recognition while preserving speech.

## Requirements
### Requirement: Captured audio is lightly cleaned before recognition
The system SHALL apply deterministic, low-CPU local audio cleanup to captured microphone PCM before that audio is sent to the recognition engine. Cleanup SHALL be time-domain and O(n) per frame (no FFT/spectral processing), SHALL adapt to the current background level rather than using only fixed thresholds, and SHALL be biased toward preserving speech (it MUST NOT readily cut off the speaker).

#### Scenario: DC offset is removed
- **WHEN** captured PCM contains a steady non-zero DC offset
- **THEN** the cleanup stage removes the average offset before recognition receives the samples

#### Scenario: Background level is tracked adaptively
- **WHEN** the room's steady background level changes over time
- **THEN** the cleanup stage updates an estimate of the background (noise floor) from non-speech audio and references that estimate for gating, rather than relying solely on a fixed threshold

#### Scenario: Gate is balanced (hysteresis and hold)
- **WHEN** speech contains brief pauses between words or a trailing-off ending
- **THEN** the gate uses a higher open threshold than its close threshold and holds open for a short hangover period, so brief pauses and trailing speech are not attenuated away

#### Scenario: Quiet floor noise is attenuated
- **WHEN** captured PCM contains only low-level floor noise below the speech gate
- **THEN** the cleanup stage attenuates the samples toward a soft minimum gain without forcing the buffer to complete silence

#### Scenario: Speech-scale audio is preserved
- **WHEN** captured PCM contains speech-scale samples above the speech gate
- **THEN** the cleanup stage preserves the signal closely enough that recognition can still process the speech

#### Scenario: Buffered and realtime paths use the same cleanup
- **WHEN** a capture session runs through either buffered recognition or realtime audio append
- **THEN** both paths pass normalized PCM through the same local cleanup stage before recognition

#### Scenario: Cleanup remains privacy preserving
- **WHEN** local cleanup runs on captured audio
- **THEN** it does not persist raw audio, transcript text, API keys, or target application text

### Requirement: Automatic gain for quiet speech
The system SHALL boost quiet speech toward a target level so soft speakers are easier to recognize, with a bounded maximum gain, smoothing, and clip prevention, and SHALL NOT amplify non-speech audio.

#### Scenario: Quiet speech is amplified toward the target
- **WHEN** gated-open speech is well below the target level
- **THEN** the cleanup raises gain toward the target up to a bounded maximum gain

#### Scenario: Loud speech is not over-amplified or clipped
- **WHEN** speech is already at or above the target level
- **THEN** the cleanup does not amplify it further and a limiter prevents the output from clipping the sample range

#### Scenario: Non-speech is not amplified
- **WHEN** the gate is closed (background/noise only)
- **THEN** automatic gain does not boost those samples

#### Scenario: Gain changes are smoothed
- **WHEN** the input level changes between frames
- **THEN** applied gain changes are smoothed (attack/release) so the output does not pump audibly

### Requirement: Non-speech audio is not streamed on the realtime path
The realtime path SHALL avoid sending sustained non-speech audio to the recognition provider, while preserving speech onsets, so silence is not uploaded and recognition still receives complete utterances.

#### Scenario: Sustained non-speech is not appended
- **WHEN** the gate has been closed for the hangover period during a realtime session (sustained non-speech)
- **THEN** the system stops appending those frames to the realtime stream

#### Scenario: Speech onset includes pre-roll lead-in
- **WHEN** speech resumes after non-speech was skipped
- **THEN** the system appends the buffered pre-roll lead-in before the new speech so the onset is not clipped

#### Scenario: Brief intra-speech pauses keep streaming
- **WHEN** a pause shorter than the hangover period occurs between words
- **THEN** the system keeps streaming so words around the pause are not dropped

#### Scenario: Buffered path keeps the whole utterance
- **WHEN** recognition runs over the buffered/batch path
- **THEN** the spoken audio is preserved (at most leading/trailing silence is trimmed), so non-speech suppression never drops spoken words on that path
