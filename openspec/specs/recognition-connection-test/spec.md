# recognition-connection-test Specification

## Purpose
Defines the settings-side capability scan that resolves recognition endpoint support without running a full dictation session.
## Requirements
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

### Requirement: Test connection uses saved settings and secured credential
The test-connection action SHALL build its request from the persisted settings and the securely stored credential, and SHALL NOT require the user to paste secrets specifically for the test or expose the plaintext key.

#### Scenario: Credential sourced from Keychain or environment
- **WHEN** the test-connection action needs the API key
- **THEN** it obtains the key via the same credential resolution used elsewhere (environment override, otherwise Keychain) and never returns the plaintext key to the frontend

#### Scenario: Endpoint and model sourced from persisted settings
- **WHEN** the test-connection action builds the probe request
- **THEN** it uses the endpoint base URL and model currently stored in settings, so the test reflects exactly what a real session would use

### Requirement: Test connection does not block the UI
The explicit runtime-path test SHALL keep settings UI progress bounded and step-labeled.

#### Scenario: Step-labeled progress
- **WHEN** the explicit test is running
- **THEN** the UI labels the current step: saving settings, saving key, reading settings, selecting channel, testing provider, or completed

#### Scenario: Terminal result
- **WHEN** the explicit test completes, fails, or times out
- **THEN** the progress state is replaced by a success or failure result and the button becomes usable again

### Requirement: Test connection availability
The test-connection action SHALL be available wherever recognition setup is edited.

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the test-connection action is available alongside the endpoint/model/API-key form

### Requirement: Detected capability is persisted and reused
The system SHALL persist the resolved endpoint profile — supported paths, the working realtime session shape, batch-fallback availability, and the endpoint/model it was measured against — and SHALL reuse it instead of re-resolving on every session. Resolution SHALL run during onboarding and be available on demand; the persisted profile SHALL be invalidated when the configuration it was measured against changes.

#### Scenario: Profile persisted
- **WHEN** capability resolution completes successfully
- **THEN** the system persists the supported paths, realtime session shape, batch-fallback availability, and the endpoint and model it was measured against

#### Scenario: Onboarding records the profile
- **WHEN** the user completes the recognition step of onboarding with a valid endpoint, model, and credential
- **THEN** the system resolves and persists the endpoint profile so later sessions do not need to re-resolve

#### Scenario: Persisted profile reused without re-resolving
- **WHEN** a voice session starts and a fresh persisted profile exists for the current endpoint and model
- **THEN** the system uses the profile to select the recognition path and realtime session shape without resolving again

#### Scenario: Configuration change invalidates the persisted profile
- **WHEN** the endpoint base URL, model, or credential changes
- **THEN** the persisted profile is invalidated (or marked stale) so it is not used until it is re-resolved

#### Scenario: Manual re-resolve
- **WHEN** the user triggers the connection action again
- **THEN** the system re-resolves and replaces the persisted profile with the new result

