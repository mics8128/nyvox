# text-post-processing Specification

## Purpose
TBD - created by archiving change build-efficient-voice-input. Update Purpose after archive.
## Requirements
### Requirement: Final transcript normalization
The system SHALL normalize recognized text into user-insertable final text before system insertion.

#### Scenario: Basic cleanup
- **WHEN** recognition returns leading spaces, trailing spaces, or repeated whitespace
- **THEN** the post processor returns text with normalized whitespace

#### Scenario: Empty transcript
- **WHEN** recognition returns no meaningful text after cleanup
- **THEN** the post processor returns an empty result and prevents text insertion

### Requirement: Traditional Chinese output profile
The system SHALL provide a Traditional Chinese output profile as the default text profile.

#### Scenario: Chinese transcript produced
- **WHEN** recognition returns Chinese text under the default profile
- **THEN** the post processor emits Traditional Chinese text suitable for Taiwan users

#### Scenario: Simplified Chinese appears
- **WHEN** recognition output contains Simplified Chinese characters under the default profile
- **THEN** the post processor converts supported characters to Traditional Chinese

### Requirement: Mixed Chinese and English formatting
The system SHALL format mixed Chinese and English transcripts with readable spacing and punctuation rules.

#### Scenario: English term inside Chinese sentence
- **WHEN** recognition returns an English word or acronym inside a Chinese sentence
- **THEN** the post processor preserves the English term and applies configured spacing rules

#### Scenario: Spoken punctuation
- **WHEN** recognition returns spoken punctuation tokens such as comma, period, question mark, or newline commands
- **THEN** the post processor converts supported tokens into the configured punctuation characters

### Requirement: User vocabulary hook
The system SHALL provide a vocabulary hook for preferred terms, names, and domain phrases.

#### Scenario: Preferred term configured
- **WHEN** recognition returns a phrase matching a configured vocabulary alias
- **THEN** the post processor replaces it with the preferred term

#### Scenario: No vocabulary match
- **WHEN** recognition text has no configured vocabulary match
- **THEN** the post processor leaves the text unchanged except for other enabled normalization rules

### Requirement: Partial transcript stability
The system SHALL apply post-processing to streaming partial transcripts so that visible deltas remain monotonic and do not flicker between formats during a single session.

#### Scenario: Partial delta arrives
- **WHEN** a streaming partial transcript delta is delivered to post-processing
- **THEN** the post processor produces a display-stable partial result that does not retract previously displayed characters except when the upstream transcript itself revises them

#### Scenario: Final transcript replaces partials
- **WHEN** the streaming completed event delivers the final transcript
- **THEN** the post processor reapplies the full normalization and emits the final text for insertion, replacing any partial display in a single update

