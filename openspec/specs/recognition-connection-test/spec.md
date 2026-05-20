# recognition-connection-test Specification

## Purpose
TBD - created by archiving change recognition-connection-test. Update Purpose after archive.
## Requirements
### Requirement: Test connection against the configured endpoint
The system SHALL provide a test-connection action that probes the configured OpenAI-compatible recognition endpoint using the currently saved endpoint base URL, model, and API key, and reports a stable result without running a full dictation session.

#### Scenario: Successful probe
- **WHEN** the user triggers the test-connection action and the endpoint accepts the probe request
- **THEN** the system reports success including the detected provider capability classification (e.g., batch-only or batch+sse)

#### Scenario: Authentication failure
- **WHEN** the test-connection probe is rejected because the API key is invalid or unauthorized
- **THEN** the system reports a failure with a stable authentication error and a human-readable message, and does not report success

#### Scenario: Endpoint or network failure
- **WHEN** the test-connection probe cannot reach the endpoint or times out
- **THEN** the system reports a failure distinguishing network-unreachable / timeout from authentication failure

#### Scenario: Missing configuration
- **WHEN** the test-connection action runs while the endpoint base URL or model is empty, or no API key is available from the Keychain or environment
- **THEN** the system reports a configuration/credential-missing failure and does not attempt a network request that cannot succeed

### Requirement: Test connection uses saved settings and secured credential
The test-connection action SHALL build its request from the persisted settings and the securely stored credential, and SHALL NOT require the user to paste secrets specifically for the test or expose the plaintext key.

#### Scenario: Credential sourced from Keychain or environment
- **WHEN** the test-connection action needs the API key
- **THEN** it obtains the key via the same credential resolution used elsewhere (environment override, otherwise Keychain) and never returns the plaintext key to the frontend

#### Scenario: Endpoint and model sourced from persisted settings
- **WHEN** the test-connection action builds the probe request
- **THEN** it uses the endpoint base URL and model currently stored in settings, so the test reflects exactly what a real session would use

### Requirement: Test connection does not block the UI
The test-connection action SHALL perform its network probe without freezing the settings UI, and SHALL surface intermediate progress.

#### Scenario: In-progress state
- **WHEN** the test-connection probe is running
- **THEN** the UI shows a testing/in-progress state and the settings window remains responsive

#### Scenario: Result replaces progress state
- **WHEN** the probe completes or fails
- **THEN** the in-progress state is replaced by the success classification or the failure message

### Requirement: Test connection availability
The test-connection action SHALL be available wherever recognition setup is edited.

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the test-connection action is available alongside the endpoint/model/API-key form

