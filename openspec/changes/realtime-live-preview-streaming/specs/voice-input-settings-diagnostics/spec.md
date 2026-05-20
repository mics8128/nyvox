## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint, a single recognition model, recognition prompt, capture limits, output mode, developer mode, the persisted endpoint capability, onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a separate realtime model setting, a user-facing partial-transcript toggle, or a language-profile selector; live preview follows the detected capability and language guidance is expressed through the recognition prompt.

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

#### Scenario: Recognition model configured
- **WHEN** the user edits the recognition model
- **THEN** batch, SSE, and realtime capability probes use that same model and the scan records which endpoint modes support it

#### Scenario: Output mode configured
- **WHEN** the user selects auto-insert or clipboard-only output mode
- **THEN** subsequent sessions apply that output mode after post-processing final text
