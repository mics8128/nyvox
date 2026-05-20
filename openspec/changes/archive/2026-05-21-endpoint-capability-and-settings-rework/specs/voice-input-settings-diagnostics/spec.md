## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint, recognition model, recognition prompt, capture limits, output mode, developer mode, the persisted endpoint capability, onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a user-facing partial-transcript toggle or a language-profile selector; live preview follows the detected capability and language guidance is expressed through the recognition prompt.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Activation mode configured
- **WHEN** the user selects push-to-talk or toggle activation mode
- **THEN** the system persists the choice and subsequent sessions use that activation behavior

#### Scenario: Recognition prompt configured
- **WHEN** the user edits the recognition prompt
- **THEN** the system persists the prompt and passes exactly its content to the provider as the recognition prompt for subsequent sessions; an empty prompt sends no prompt (and therefore no language hint)

#### Scenario: Output mode configured
- **WHEN** the user selects auto-insert or clipboard-only output mode
- **THEN** subsequent sessions apply that output mode after post-processing final text

#### Scenario: Onboarding state persisted
- **WHEN** the user completes first-run onboarding and acknowledges remote recognition disclosure
- **THEN** the system persists completion and acknowledgement state without storing API keys in plain settings

## ADDED Requirements

### Requirement: Developer mode gates advanced diagnostics
The system SHALL provide a developer-mode setting, off by default, that gates advanced diagnostics and implementation-detail fields. With developer mode off, the user-facing UI SHALL show only the essential surfaces; with it on, the Diagnostics section and advanced fields SHALL be revealed. Any diagnostic field that is shown SHALL reflect a real persisted or measured value, never a hardcoded placeholder.

#### Scenario: Developer mode off (default)
- **WHEN** developer mode is off
- **THEN** the Diagnostics section is hidden and advanced fields (credential source, upload encoder, realtime endpoint and model, network internals, capability-scan detail, realtime smoke test, last-session detail) are not shown

#### Scenario: Developer mode on
- **WHEN** the user enables developer mode
- **THEN** the Diagnostics section and the advanced fields become visible

#### Scenario: Advanced diagnostics are real, not placeholders
- **WHEN** advanced diagnostics are shown
- **THEN** the provider capability reflects the persisted scan result, and any value that cannot be measured or persisted is omitted rather than displayed as a fixed placeholder
