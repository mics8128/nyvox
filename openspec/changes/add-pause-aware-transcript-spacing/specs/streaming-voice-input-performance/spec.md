## ADDED Requirements

### Requirement: Pause-spacing diagnostics are privacy-preserving
The system SHALL record privacy-preserving metadata for realtime pause-aware segment joins when diagnostics are emitted. Diagnostics SHALL identify timing and decision categories without storing raw audio, transcript bodies, API keys, clipboard payloads, or target application text.

#### Scenario: Long pause spacing recorded
- **WHEN** the runtime joins realtime turn segments and inserts a space because the pause reached the configured threshold
- **THEN** diagnostics record the pause duration or bucket and the `inserted_space` decision without recording either segment's transcript text

#### Scenario: Short pause join recorded
- **WHEN** the runtime joins realtime turn segments using the existing character-aware join because the pause is below the configured threshold
- **THEN** diagnostics may record the pause duration or bucket and the `existing_join` decision without recording either segment's transcript text

#### Scenario: Diagnostics omitted
- **WHEN** no diagnostics sink or field is available for a session
- **THEN** pause-aware spacing still applies to the transcript output and the absence of pause-spacing diagnostics does not change user-facing behavior
