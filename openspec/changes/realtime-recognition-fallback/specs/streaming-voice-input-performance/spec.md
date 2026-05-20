## ADDED Requirements

### Requirement: Realtime transport failure falls back to batch recognition
The system SHALL recover from a realtime recognition transport failure by recognizing the already-buffered audio over the batch path, instead of failing the session, whenever the buffered audio is available and the failure is recoverable. The system SHALL produce exactly one terminal recognition outcome per session.

#### Scenario: WebSocket fails mid-recording
- **WHEN** the realtime stream disconnects, returns a protocol error, or fails to append audio while the user is still recording
- **THEN** the realtime worker marks the session degraded and stops streaming without emitting a terminal failure
- **AND** capture continues buffering audio, and on finalization the system recognizes the buffered segment over the batch path

#### Scenario: WebSocket fails at or after the stop signal
- **WHEN** the realtime stream fails during commit or while awaiting the final transcript after the user releases or toggles off
- **THEN** the system recognizes the buffered audio segment over the batch path rather than reporting a terminal failure

#### Scenario: Single terminal outcome
- **WHEN** a recoverable realtime failure has triggered the batch fallback for a session generation
- **THEN** the realtime worker does not emit a terminal transcript or failure for that generation, and only the batch path may complete it

#### Scenario: Non-recoverable failure is not retried
- **WHEN** the failure is missing configuration, a missing credential, or a realtime-model resolution error
- **THEN** the system does not attempt a batch fallback (the batch path shares the same configuration and credential) and reports the stable terminal failure directly

#### Scenario: Batch fallback also fails
- **WHEN** the batch fallback recognition itself fails after a recoverable realtime failure
- **THEN** the system reports a stable terminal failure and preserves the last partial transcript when one is available
