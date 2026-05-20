## ADDED Requirements

### Requirement: Recognition path selected from persisted capability
The system SHALL select the recognition path for a session from the persisted capability scan result rather than attempting the realtime path on every session. The runtime WebSocket→batch fallback still applies to unexpected mid-session failures.

#### Scenario: Realtime capability uses the realtime path
- **WHEN** a session starts and the persisted capability for the current endpoint and model is `realtime`
- **THEN** the system opens the realtime streaming path

#### Scenario: Non-realtime capability uses the batch path directly
- **WHEN** a session starts and the persisted capability is `batch+sse` or `batch-only`
- **THEN** the system recognizes over the batch path and does not open a realtime WebSocket connection

#### Scenario: Unknown or stale capability
- **WHEN** a session starts and no fresh persisted capability exists for the current endpoint and model
- **THEN** the system attempts the realtime path and relies on the existing WebSocket→batch fallback if it does not succeed

### Requirement: Live preview availability follows detected capability
The system SHALL make live partial-transcript preview availability follow the detected capability rather than a separate user preference.

#### Scenario: Realtime path shows live preview
- **WHEN** a session runs on the realtime path
- **THEN** the HUD shows live partial-transcript preview as recognition streams

#### Scenario: Batch path shows no live-while-speaking preview
- **WHEN** a session runs on the batch path
- **THEN** the HUD shows a waiting/recognizing state without implying live-while-speaking partial text, and there is no user setting that claims to enable live preview on a non-streaming provider
