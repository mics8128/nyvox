## MODIFIED Requirements

### Requirement: Permission diagnostics
The system SHALL report the actual operating-system permission state for microphone, Accessibility, and Input Monitoring (re-queried from the platform, never a hardcoded ready state), and SHALL provide an in-application flow to grant each missing permission and to recover when a granted permission is not yet effective for the running process.

#### Scenario: Permission healthy
- **WHEN** microphone, Accessibility, and Input Monitoring permissions are available
- **THEN** diagnostics report the voice input system as ready

#### Scenario: Permission blocked
- **WHEN** any required permission is missing or blocked by the operating system
- **THEN** diagnostics report the specific blocked permission by re-querying the platform and provide a remediation pointer to the relevant System Settings pane

#### Scenario: User requests a missing permission
- **WHEN** the user invokes the grant action for a missing permission
- **THEN** the system triggers the operating-system permission prompt for that permission (registering the application into the relevant Accessibility or Input Monitoring list where applicable) and opens the corresponding System Settings privacy pane

#### Scenario: Permission granted while the prompt is shown
- **WHEN** a permission is missing and the permission surface is visible
- **THEN** the system periodically re-checks permission state and reflects a newly granted permission without requiring a manual reload

#### Scenario: Accessibility granted but not yet effective
- **WHEN** Accessibility has been granted but text insertion (event posting) is still not effective for the running process
- **THEN** the system detects this stale state and offers the user a relaunch action so the grant takes effect

## ADDED Requirements

### Requirement: Re-open onboarding from settings
The system SHALL let the user re-open the first-run onboarding wizard after it has been completed, without clearing existing settings or credentials.

#### Scenario: User re-opens onboarding
- **WHEN** the user invokes the re-open onboarding action from settings
- **THEN** the system resets only the onboarding completion state and presents the onboarding wizard again

#### Scenario: Settings preserved across re-onboarding
- **WHEN** onboarding is re-opened
- **THEN** the configured endpoint, model, API key, and hotkey remain unchanged
