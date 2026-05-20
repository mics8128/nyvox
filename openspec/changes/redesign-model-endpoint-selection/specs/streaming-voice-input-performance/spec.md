## MODIFIED Requirements

### Requirement: Recognition path selected from persisted capability
The system SHALL select the recognition path for a session from the persisted endpoint profile and the user's path preference, rather than attempting the realtime path on every session. When more than one path is proven, the user preference decides (default batch+SSE); when only one path is proven, it is used. The realtime path SHALL be opened with the profile's recorded session shape. The runtime WebSocket→batch fallback still applies to unexpected mid-session failures.

#### Scenario: Realtime preferred and proven
- **WHEN** a session starts, the profile proves realtime for the current endpoint and model, and the user's preference is realtime (or realtime is the only proven path)
- **THEN** the system opens the realtime streaming path using the profile's recorded session shape

#### Scenario: Robust path preferred or only batch proven
- **WHEN** a session starts and either the user prefers the robust path or the profile proves only batch+SSE / batch-only
- **THEN** the system recognizes over the batch (or batch+SSE) path and does not open a realtime WebSocket connection

#### Scenario: Default preference is the robust path
- **WHEN** the profile proves both batch+SSE and realtime and the user has expressed no preference
- **THEN** the system defaults to the batch+SSE path

#### Scenario: Unknown or stale profile
- **WHEN** a session starts and no fresh profile exists for the current endpoint and model
- **THEN** the system re-resolves capability (catalog lookup or behavioral probe) before driving the session, falling back to the batch path if realtime cannot be proven

### Requirement: Realtime transport failure falls back to batch recognition
The system SHALL recover from a realtime recognition transport failure by recognizing the already-buffered audio over the batch path whenever a batch path is available and the failure is recoverable. When the primary model has no batch path, the system SHALL use the configured batch-fallback model for recovery; when no batch fallback is available at all, the system SHALL report a stable terminal failure that preserves any final/partial text rather than failing silently. The system SHALL produce exactly one terminal recognition outcome per session.

#### Scenario: WebSocket fails mid-recording with a batch path
- **WHEN** the realtime stream disconnects, returns a protocol error, or fails to append audio while the user is still recording, and a batch path (same model or the configured fallback model) is available
- **THEN** the realtime worker marks the session degraded without emitting a terminal failure, capture keeps buffering, and on finalization the buffered segment is recognized over the batch path

#### Scenario: Realtime-only model uses the fallback model
- **WHEN** a recoverable realtime failure occurs for a realtime-only primary model (no batch path)
- **THEN** the system recognizes the buffered audio over the batch path using the configured batch-fallback model

#### Scenario: No batch fallback available
- **WHEN** a recoverable realtime failure occurs, the primary model has no batch path, and no batch-fallback model is configured
- **THEN** the system reports a stable terminal failure that preserves the last partial transcript for copy/retry instead of discarding it

#### Scenario: Single terminal outcome
- **WHEN** a recoverable realtime failure has triggered the batch fallback for a session generation
- **THEN** the realtime worker does not emit a terminal transcript or failure for that generation, and only the batch path may complete it

#### Scenario: Non-recoverable failure is not retried
- **WHEN** the failure is missing configuration, a missing credential, or a realtime-model resolution error
- **THEN** the system does not attempt a batch fallback and reports the stable terminal failure directly

#### Scenario: Batch fallback also fails
- **WHEN** the batch fallback recognition itself fails after a recoverable realtime failure
- **THEN** the system reports a stable terminal failure and preserves the last partial transcript when one is available
