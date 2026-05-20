## ADDED Requirements

### Requirement: SSE streaming failure falls back to batch recognition
When a session runs over the SSE streaming path and that stream fails (for example a streaming/parse failure or a stream that cannot complete), the system SHALL recognize the buffered audio over the plain batch path before surfacing a failure, so a streaming hiccup yields a clean single transcript instead of a hard error. The system SHALL still produce exactly one terminal recognition outcome per session.

#### Scenario: SSE failure recovers over batch
- **WHEN** the SSE streaming attempt for a session returns a streaming failure while the buffered audio is still available
- **THEN** the system recognizes that audio over the plain batch path and uses its result as the session outcome

#### Scenario: Batch recovery also fails
- **WHEN** the plain batch recovery after an SSE failure itself fails
- **THEN** the system reports a stable terminal failure and preserves any partial transcript already shown
