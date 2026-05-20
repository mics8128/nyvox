## MODIFIED Requirements

### Requirement: Windows native insertion diagnostics
The system SHALL report native Windows text insertion readiness separately from microphone, hotkey, credential, and generic insertion readiness.

#### Scenario: Native insertion ready
- **WHEN** Nyvox runs on Windows and a foreground text target is available for injected Unicode input
- **THEN** diagnostics report Windows AutoInsert readiness as healthy and identify the backend as `sendinput-unicode`

#### Scenario: Native insertion target missing
- **WHEN** Nyvox runs on Windows and no foreground insertion target is available
- **THEN** diagnostics report Windows AutoInsert readiness as unavailable with guidance to focus a writable text target

#### Scenario: Native insertion clipboard-free
- **WHEN** Nyvox reports Windows native insertion diagnostics
- **THEN** diagnostics state that automatic insertion is clipboard-free
