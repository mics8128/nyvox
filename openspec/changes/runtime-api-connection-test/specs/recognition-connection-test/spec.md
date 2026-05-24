## MODIFIED Requirements

### Requirement: Test connection against the configured endpoint
The system SHALL provide an explicit connection action that saves submitted provider settings and then sends one bounded real recognition API request using the same endpoint, credential, model role, request construction, and explicit channel setting used by actual voice recognition. Provider setting edits SHALL NOT automatically run this action. The action SHALL report a stable terminal result naming the runtime path that was tested.

#### Scenario: Provider edits do not auto-test
- **WHEN** the user edits the API key, endpoint, provider mode, or model field
- **THEN** the system persists the configuration without sending recognition API traffic and marks the connection state as needing an explicit test

#### Scenario: Explicit test uses runtime request construction
- **WHEN** the user triggers the connection action
- **THEN** the system builds the request with the saved endpoint/model, secured credential, prompt/language options, explicit channel setting, profile, and upload encoder selection used by runtime recognition

#### Scenario: Batch path tested
- **WHEN** the saved channel setting is batch
- **THEN** the explicit test sends one small synthetic audio segment through the same batch transcription path and reports success only when the provider request completes successfully

#### Scenario: SSE path tested
- **WHEN** the saved channel setting is SSE
- **THEN** the explicit test sends one small synthetic audio segment through the same SSE transcription path and accepts SSE only when stream events are observed

#### Scenario: Realtime path tested
- **WHEN** the saved channel setting is realtime
- **THEN** the explicit test opens the realtime transcription session with the saved realtime shape, appends synthetic audio, commits it, and reports the realtime path result

#### Scenario: No fallback route
- **WHEN** the selected channel fails or is unsupported
- **THEN** the system reports that channel failure and does not retry a fallback batch or alternate channel

#### Scenario: Authentication failure
- **WHEN** the provider rejects the explicit runtime-path request because the API key is invalid or unauthorized
- **THEN** the system reports a stable authentication failure and does not report success

#### Scenario: Endpoint or network failure
- **WHEN** the explicit runtime-path request cannot reach the endpoint or times out
- **THEN** the system reports a failure distinguishing network-unreachable / timeout from authentication failure

#### Scenario: Missing configuration
- **WHEN** the connection action runs while endpoint/model is empty or no credential is available
- **THEN** the system reports configuration/credential-missing failure and does not attempt a provider request that cannot succeed

### Requirement: Test connection does not block the UI
The explicit runtime-path test SHALL keep settings UI progress bounded and step-labeled.

#### Scenario: Step-labeled progress
- **WHEN** the explicit test is running
- **THEN** the UI labels the current step: saving settings, saving key, reading settings, selecting channel, testing provider, or completed

#### Scenario: Terminal result
- **WHEN** the explicit test completes, fails, or times out
- **THEN** the progress state is replaced by a success or failure result and the button becomes usable again
