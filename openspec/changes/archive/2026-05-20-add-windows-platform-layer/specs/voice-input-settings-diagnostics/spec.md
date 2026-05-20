## MODIFIED Requirements

### Requirement: API key storage
The system SHALL store API keys through the OS-backed platform credential integration in release builds and SHALL never persist keys to plain configuration files.

#### Scenario: macOS Keychain available
- **WHEN** the user saves an API key on macOS and the system keychain is reachable
- **THEN** the key is written to the keychain under a Nyvox-scoped service identifier and excluded from any exported config or diagnostics file

#### Scenario: Windows credential store available
- **WHEN** the user saves an API key on Windows and the OS-backed credential store is reachable
- **THEN** the key is written through the platform credential integration under a Nyvox-scoped service identifier and excluded from any exported config or diagnostics file

#### Scenario: Platform credential store unavailable
- **WHEN** the release platform credential store is not reachable
- **THEN** the system refuses to persist the API key, surfaces a stable storage error, and prompts the user to resolve the credential storage issue

#### Scenario: Development credential source
- **WHEN** an explicit development credential source provides an API key at startup or in a debug build
- **THEN** the system uses that key for the session and displays a credential-source indicator in the UI without writing the key to plain release settings

### Requirement: Permission diagnostics
The system SHALL expose platform-specific diagnostic status for microphone access, hotkey delivery, and text insertion readiness required for voice input.

#### Scenario: macOS permission healthy
- **WHEN** microphone, Accessibility, and Input Monitoring permissions are available on macOS
- **THEN** diagnostics report the voice input system as ready

#### Scenario: macOS permission blocked
- **WHEN** any required macOS permission is missing or blocked by the operating system
- **THEN** diagnostics report the specific blocked permission and provide a remediation pointer to the relevant System Settings pane

#### Scenario: Windows readiness healthy
- **WHEN** microphone access, input device availability, hotkey registration, and insertion support are available on Windows
- **THEN** diagnostics report the voice input system as ready

#### Scenario: Windows readiness blocked
- **WHEN** microphone access, input device availability, hotkey registration, or insertion support is blocked on Windows
- **THEN** diagnostics report the specific blocked capability and provide Windows-appropriate remediation guidance without showing macOS System Settings links
