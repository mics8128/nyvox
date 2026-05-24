## MODIFIED Requirements

### Requirement: Persisted endpoint profile
The system SHALL persist endpoint profile data only from explicit runtime-path tests or actual runtime observations, and SHALL NOT infer untested paths from field edits or model discovery alone.

#### Scenario: Explicit test persists proven path
- **WHEN** an explicit runtime-path test succeeds
- **THEN** the system persists the path capability proven by that request for the current endpoint/model

#### Scenario: Untested paths are not inferred
- **WHEN** an explicit runtime-path test proves only batch, SSE, or realtime
- **THEN** the system does not mark other paths as supported unless they were already freshly proven for the same endpoint/model

#### Scenario: Discovery does not mark capability
- **WHEN** model discovery succeeds
- **THEN** the system may update the model dropdown but does not persist endpoint profile capability from discovery alone
