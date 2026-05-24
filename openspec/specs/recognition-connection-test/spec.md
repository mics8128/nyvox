# recognition-connection-test Specification

## Purpose
Defines the settings-side provider setup test that verifies saved recognition configuration without sending transcription audio or proving runtime provider capability.

## Requirements

### Requirement: Test connection against the configured endpoint
The system SHALL provide an explicit connection action that runs the provider setup sequence without sending transcription audio or resolving provider capability. Provider setting edits SHALL NOT automatically run this action. The action SHALL report a stable, plain-language terminal result and SHALL NOT send transcription or realtime provider traffic.

#### Scenario: Provider edits do not auto-test
- **WHEN** the user edits the API key, endpoint, provider mode, or model field
- **THEN** the system persists the configuration without sending transcription/realtime provider traffic and marks the connection state as needing an explicit test

#### Scenario: Explicit test runs setup sequence
- **WHEN** the user triggers the connection action
- **THEN** the system saves endpoint/model/provider mode, saves a typed API key when present, reads settings back, and runs model discovery for the OpenAI provider path

#### Scenario: Successful setup test does not persist provider capability
- **WHEN** the explicit setup test succeeds
- **THEN** the system reports success without marking SSE, realtime, or batch provider support as newly proven

#### Scenario: Custom endpoint skips model discovery
- **WHEN** the explicit setup test runs for a custom endpoint
- **THEN** the system skips `/v1/models` discovery and leaves model entry manual

#### Scenario: Missing configuration
- **WHEN** the connection action runs while the endpoint base URL or model field is empty in the UI
- **THEN** the system reports a configuration failure and does not attempt a provider request

### Requirement: Test connection uses saved settings and secured credential
The test-connection action SHALL persist submitted provider settings and any submitted API key through existing backend commands, and SHALL NOT expose the plaintext key.

#### Scenario: Credential saved securely
- **WHEN** the test-connection action runs while an API key is typed in the UI
- **THEN** it sends the key only to the backend credential save command and never returns the plaintext key to the frontend

#### Scenario: Endpoint and model sourced from persisted settings
- **WHEN** the test-connection action returns
- **THEN** the returned settings reflect the endpoint base URL and model stored by the same action

### Requirement: Test connection does not block the UI
The test-connection action SHALL complete without freezing the settings UI, and the UI SHALL leave the in-progress state with success, failure, or timeout.

#### Scenario: In-progress state
- **WHEN** the explicit test request is running
- **THEN** the UI shows a testing/in-progress state and the settings window remains responsive

#### Scenario: Result replaces progress state
- **WHEN** the test completes or fails
- **THEN** the in-progress state is replaced by the success classification or the failure message

#### Scenario: Step-labeled progress
- **WHEN** a connection test is running
- **THEN** the UI labels the active step so settings save, key save, settings readback, and discovery can be distinguished

### Requirement: Test connection availability
The test-connection action SHALL be available wherever recognition setup is edited.

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the test-connection action is available alongside the endpoint/model/API-key form
