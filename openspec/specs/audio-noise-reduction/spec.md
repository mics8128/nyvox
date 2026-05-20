# audio-noise-reduction Specification

## Purpose
TBD - created by archiving change add-basic-audio-noise-reduction. Update Purpose after archive.
## Requirements
### Requirement: Captured audio is lightly cleaned before recognition
The system SHALL apply deterministic local audio cleanup to captured microphone PCM before that audio is sent to the recognition engine.

#### Scenario: DC offset is removed
- **WHEN** captured PCM contains a steady non-zero DC offset
- **THEN** the cleanup stage removes the average offset before recognition receives the samples

#### Scenario: Quiet floor noise is attenuated
- **WHEN** captured PCM contains only low-level floor noise below the speech gate
- **THEN** the cleanup stage attenuates the samples without forcing the buffer to complete silence

#### Scenario: Speech-scale audio is preserved
- **WHEN** captured PCM contains speech-scale samples above the speech gate
- **THEN** the cleanup stage preserves the signal scale closely enough that recognition can still process the speech

#### Scenario: Buffered and realtime paths use the same cleanup
- **WHEN** a capture session runs through either buffered recognition or realtime audio append
- **THEN** both paths pass normalized PCM through the same local cleanup stage before recognition

#### Scenario: Cleanup remains privacy preserving
- **WHEN** local cleanup runs on captured audio
- **THEN** it does not persist raw audio, transcript text, API keys, or target application text

