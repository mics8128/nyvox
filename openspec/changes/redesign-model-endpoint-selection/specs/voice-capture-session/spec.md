## MODIFIED Requirements

### Requirement: Silence-only short-circuit
The system SHALL avoid sending audio to the recognition engine when the captured audio contains no detectable speech. The speech/silence decision SHALL be based on the loudest short analysis window's energy rather than the whole-segment mean, so that quiet or sparse speech surrounded by leading/trailing silence or pauses is not discarded as silence.

#### Scenario: Entire capture is silence
- **WHEN** the session ends and no analysis window reaches the configured energy threshold for at least the configured minimum duration
- **THEN** the system completes the session with an empty-input result, does not invoke the recognition engine, and records the silence short-circuit in diagnostics

#### Scenario: Quiet or sparse speech is not discarded
- **WHEN** the captured audio contains quiet or sparse speech whose whole-segment mean energy is below the threshold but whose loudest analysis window is at or above it
- **THEN** the system treats the capture as speech and proceeds to recognition rather than short-circuiting as silence

#### Scenario: Capture below minimum duration
- **WHEN** the captured audio does not reach the configured minimum duration
- **THEN** the system completes the session with an empty-input result and does not invoke the recognition engine
