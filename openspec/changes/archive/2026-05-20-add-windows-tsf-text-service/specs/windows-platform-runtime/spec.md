## ADDED Requirements

### Requirement: Windows TSF readiness diagnostics
The system SHALL report Windows TSF text service readiness separately from microphone, hotkey, credential, and generic insertion readiness.

#### Scenario: TSF ready
- **WHEN** Nyvox runs on Windows and the Nyvox TSF text service is registered, architecture-compatible, active, reachable through IPC, and focused on a writable text context
- **THEN** diagnostics report TSF insertion readiness as healthy

#### Scenario: TSF not installed
- **WHEN** Nyvox runs on Windows and the Nyvox TSF text service is not registered
- **THEN** diagnostics report TSF insertion readiness as unavailable with Windows remediation guidance for installing or registering the service

#### Scenario: TSF registered but inactive
- **WHEN** Nyvox runs on Windows and the Nyvox TSF text service is registered but not active or not selected for the focused text context
- **THEN** diagnostics report TSF insertion readiness as inactive and explain that AutoInsert requires the Nyvox text service to be active

#### Scenario: TSF IPC unavailable
- **WHEN** Nyvox runs on Windows and the TSF text service is registered but the Nyvox app cannot reach the active service instance through IPC
- **THEN** diagnostics report TSF insertion readiness as disconnected and preserve any final transcript text on insertion failure

### Requirement: Windows TSF packaging diagnostics
The system SHALL expose enough registration status to verify and clean up TSF installation during development and release packaging.

#### Scenario: Architecture mismatch detected
- **WHEN** the installed TSF component architecture does not match the active Windows environment required for the focused target
- **THEN** diagnostics report an architecture mismatch rather than claiming TSF insertion readiness

#### Scenario: Registration cleanup verified
- **WHEN** the user or installer unregisters the Nyvox TSF text service
- **THEN** diagnostics no longer report stale Nyvox TSF profiles or COM server entries as active
