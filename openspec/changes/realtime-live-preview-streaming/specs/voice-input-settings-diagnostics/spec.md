## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint, recognition model (batch), realtime model, recognition prompt, capture limits, output mode, developer mode, the persisted endpoint capability, onboarding completion, and remote-disclosure acknowledgement. The realtime model SHALL default to mirroring the batch model and SHALL be editable only in developer mode. The system SHALL NOT expose a user-facing partial-transcript toggle or a language-profile selector; live preview follows the detected capability and language guidance is expressed through the recognition prompt.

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

#### Scenario: Realtime model configured
- **WHEN** the developer-mode realtime model is empty
- **THEN** realtime sessions use the batch model as the realtime model; and **WHEN** it is set to a realtime-capable model such as a streaming transcription model, realtime sessions use that model while the batch and SSE paths continue to use the batch model

#### Scenario: Output mode configured
- **WHEN** the user selects auto-insert or clipboard-only output mode
- **THEN** subsequent sessions apply that output mode after post-processing final text
