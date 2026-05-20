## MODIFIED Requirements

### Requirement: First-run onboarding
The system SHALL guide new users through first-run onboarding before allowing production voice recognition sessions, using highly concise copy and only displaying necessary instructions to minimize user friction.

#### Scenario: Remote recognition disclosure not acknowledged
- **WHEN** the user has not acknowledged the remote-recognition disclosure
- **THEN** onboarding explains that MVP audio is sent to the configured OpenAI-compatible endpoint, shows the sanitized endpoint host when available, states that API keys are stored in Keychain, and states that raw audio is not saved by default

#### Scenario: Endpoint and credential setup
- **WHEN** onboarding reaches recognition setup
- **THEN** the user can configure endpoint base URL, API key, model, and language profile, and can run a capability test before continuing

#### Scenario: Required permissions missing
- **WHEN** microphone, Accessibility, or Input Monitoring permissions are missing during onboarding on macOS
- **THEN** onboarding shows the missing permission, why it is needed, and a remediation action that opens or points to the relevant System Settings pane

#### Scenario: Hotkey setup
- **WHEN** onboarding reaches input setup
- **THEN** the user can configure or accept a default hotkey and choose the MVP activation behavior supported by the current build

#### Scenario: Test dictation
- **WHEN** onboarding setup is complete
- **THEN** the user can run a test dictation that exercises the HUD, capture, recognition, post-processing, and selected output mode before onboarding is marked complete

### Requirement: Settings information architecture
The system SHALL organize the MVP settings UI into clear, clutter-free sections that match the voice input workflow, utilizing concise descriptions and eliminating wordy or redundant explanations.

#### Scenario: Settings opened
- **WHEN** the user opens settings
- **THEN** the UI exposes sections for General status, Recognition, Input, Output, Privacy, Diagnostics, and Advanced/Future features

#### Scenario: Recognition settings shown
- **WHEN** the Recognition section is shown
- **THEN** it includes endpoint base URL, credential source, model, language profile, partial transcript toggle, upload encoder, and provider capability classification

#### Scenario: Input settings shown
- **WHEN** the Input section is shown
- **THEN** it includes hotkey behavior, microphone device where available, capture limits, and VAD/silence settings exposed by the MVP

#### Scenario: Output settings shown
- **WHEN** the Output section is shown
- **THEN** it includes output mode, insertion behavior, target-change behavior, clipboard fallback behavior, and any platform-specific safety notes

#### Scenario: Privacy settings shown
- **WHEN** the Privacy section is shown
- **THEN** it displays the current remote-recognition disclosure state, endpoint host, raw-audio retention status, and diagnostics data policy
