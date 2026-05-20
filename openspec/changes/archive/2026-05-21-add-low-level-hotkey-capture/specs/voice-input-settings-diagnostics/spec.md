## ADDED Requirements

### Requirement: Hotkey binding settings
The settings UI SHALL expose the current activation binding, activation mode, backend selection, and validation status.

#### Scenario: Show active binding
- **WHEN** the user opens input settings
- **THEN** the UI shows the active binding label, activation mode, and the backend currently responsible for delivery

#### Scenario: Save captured binding
- **WHEN** the user confirms a captured binding
- **THEN** the system persists the normalized binding and applies it to subsequent voice sessions

#### Scenario: Candidate is read-only
- **WHEN** the user is choosing a hotkey in settings
- **THEN** the UI records a candidate through capture and does not expose a free-text hotkey entry field

#### Scenario: Invalid binding is rejected
- **WHEN** the user enters or captures a binding that cannot be parsed, normalized, or registered
- **THEN** the UI rejects the change, keeps the previous working binding, and shows a remediation message

### Requirement: Hotkey diagnostics
The diagnostics UI SHALL report hotkey backend readiness without exposing arbitrary key history.

#### Scenario: Hotkey backend healthy
- **WHEN** the configured activation binding is registered and ready
- **THEN** diagnostics report the backend kind, normalized binding label, and healthy status

#### Scenario: Hotkey backend fallback
- **WHEN** the preferred backend cannot register the configured binding but a safe fallback binding is active
- **THEN** diagnostics report both the failed binding and the active fallback without claiming the original binding is working

#### Scenario: Hotkey capture privacy
- **WHEN** the user is not actively recording a binding in settings
- **THEN** diagnostics do not store or display recent arbitrary keystrokes
