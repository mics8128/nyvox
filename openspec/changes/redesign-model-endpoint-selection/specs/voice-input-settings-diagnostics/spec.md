## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, capture limits, output mode, developer mode, the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Older settings file without new fields
- **WHEN** a settings file predating this change is loaded (no path preference, fallback model, realtime session shape, or full profile)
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

### Requirement: Endpoint and model diagnostics
The system SHALL expose recognition backend status, including configured endpoint host, primary model, batch-fallback model when applicable, credential presence, the resolved endpoint profile (supported paths, realtime session shape, batch-fallback availability), selected upload encoder, and provider compatibility.

#### Scenario: Endpoint ready
- **WHEN** the endpoint base URL, API key, and model are configured and a fresh profile exists
- **THEN** diagnostics report the recognition backend as ready and include the supported paths, the realtime session shape, and the selected path preference in effect

#### Scenario: Credential missing
- **WHEN** the selected backend requires an API key but no usable credential is available
- **THEN** diagnostics report a credential configuration error and prevent recognition startup

#### Scenario: Realtime-only model without fallback
- **WHEN** the primary model is realtime-only and no batch-fallback model is configured
- **THEN** diagnostics surface that a dropped realtime session cannot recover and prompt the user to choose a fallback model

#### Scenario: Profile stale
- **WHEN** the endpoint or model has changed since the profile was measured
- **THEN** diagnostics report the profile as stale and that capability will be re-resolved on the next connection
