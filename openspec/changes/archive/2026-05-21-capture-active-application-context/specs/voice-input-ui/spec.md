## MODIFIED Requirements

### Requirement: First-run onboarding
The system SHALL guide new users through first-run onboarding before allowing production voice recognition sessions, using highly concise copy and only displaying necessary instructions to minimize user friction. The onboarding disclosure SHALL cover both remote audio recognition and active-window-title context sharing when that setting is enabled or offered.

#### Scenario: Remote recognition disclosure not acknowledged
- **WHEN** the user has not acknowledged the remote-recognition disclosure
- **THEN** onboarding explains that MVP audio is sent to the configured OpenAI-compatible endpoint, explains that the active window title may also be sent as recognition context when active-title sharing is enabled, shows the sanitized endpoint host when available, states that API keys are stored in Keychain, and states that raw audio is not saved by default

#### Scenario: Endpoint and credential setup
- **WHEN** onboarding reaches recognition setup
- **THEN** the user can configure endpoint base URL, API key, model, and language profile, and can run a capability test before continuing

#### Scenario: Required permissions missing
- **WHEN** microphone, Accessibility, or Input Monitoring permissions are missing during onboarding on macOS
- **THEN** onboarding shows the missing permission, why it is needed, and a remediation action that opens or points to the relevant System Settings pane

#### Scenario: Hotkey setup
- **WHEN** onboarding reaches input setup
- **THEN** the user can configure or accept a default hotkey and choose the MVP activation behavior supported by the current build

#### Scenario: Active-title sharing choice visible
- **WHEN** onboarding presents remote-recognition disclosure or privacy settings
- **THEN** the user can see whether active window titles will be sent as provider context and can disable that sharing without disabling local title diagnostics
