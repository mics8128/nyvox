## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, capture limits, output mode, an output script normalization preference (Off, Traditional, or Simplified) defaulted from the active locale, Chinese text formatting preferences (auto spacing, punctuation width, and word correction) defaulted from the active locale, developer mode, the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a recognition language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint. The output script and Chinese text formatting preferences are output-only normalizations and are distinct from any recognition language profile.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Older settings file without new fields
- **WHEN** a settings file predating recent changes is loaded (no path preference, fallback model, realtime session shape, or full profile)
- **THEN** the system parses it with safe defaults, treats the endpoint profile as stale, and re-resolves capability on the next connection without manual user action

#### Scenario: Path preference configured
- **WHEN** the user selects an experience path preference and more than one path is proven
- **THEN** the system persists the choice and subsequent sessions use that path; when only one path is proven the preference has no effect

#### Scenario: Fallback model configured for realtime-only primary
- **WHEN** the primary model has no batch path and the user sets a batch-fallback model
- **THEN** the system persists it and uses it for batch recovery from realtime failures

#### Scenario: Recognition prompt defaults to a Traditional-Chinese hint
- **WHEN** recognition setup is first shown with no saved prompt
- **THEN** the recognition prompt is seeded with a Traditional-Chinese hint (clearable); an empty prompt sends no prompt to the provider

#### Scenario: Recognition model configured
- **WHEN** the user selects a primary recognition model
- **THEN** capability is resolved for that model (catalog lookup or behavioral probe) and the persisted profile records which paths and realtime session shape support it

#### Scenario: Output mode configured
- **WHEN** the user selects auto-insert or clipboard-only output mode
- **THEN** subsequent sessions apply that output mode after post-processing final text

#### Scenario: Output script configured
- **WHEN** the user selects an output script of Off, Traditional, or Simplified
- **THEN** the system persists it and applies it during post-processing of partial and final text for subsequent sessions

#### Scenario: Chinese text formatting configured
- **WHEN** the user changes auto spacing, punctuation width, or word correction
- **THEN** the system persists each preference and applies them during post-processing for subsequent sessions

#### Scenario: Older settings file without output script or formatting fields
- **WHEN** a settings file predating these changes is loaded with no output script or text formatting fields
- **THEN** the system derives them from the resolved active locale (a `system` locale resolved to the OS locale first; output script and auto spacing follow zh-TW → Traditional/on, zh-CN → Simplified/on, otherwise Off/off; punctuation width leave-unchanged; word correction off) without manual user action
