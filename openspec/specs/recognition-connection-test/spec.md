# recognition-connection-test Specification

## Purpose
TBD - created by archiving change recognition-connection-test. Update Purpose after archive.
## Requirements
### Requirement: Test connection against the configured endpoint
The system SHALL provide a single capability-scan action that probes the configured OpenAI-compatible recognition endpoint using the currently saved endpoint base URL, model, and API key, and reports a stable result without running a full dictation session. The scan SHALL detect the supported recognition ladder — batch, batch+SSE, and realtime (WebSocket audio append/commit) — in one action and report the highest supported mode. The scan SHALL probe every app-supported mode with the same configured model, SHALL continue probing remaining modes when one endpoint shape is incompatible, and SHALL NOT infer support or failure from the model name.

#### Scenario: Successful probe
- **WHEN** the user triggers the capability-scan action and the endpoint accepts the probe requests
- **THEN** the system reports success including the detected provider capability classification (`batch-only`, `batch+sse`, or `realtime`)

#### Scenario: Highest passing mode wins
- **WHEN** more than one probe path succeeds for the configured endpoint/model
- **THEN** the scan persists the highest successful mode in priority order: `realtime`, then `batch+sse`, then `batch-only`

#### Scenario: Realtime detected
- **WHEN** the endpoint accepts any app-supported realtime WebSocket probe shape and the append/commit probe does not produce a protocol or provider rejection
- **THEN** the scan classifies the endpoint as `realtime`

#### Scenario: Realtime mode skips early batch failure
- **WHEN** the configured model is not valid on `/audio/transcriptions` but a realtime WebSocket probe succeeds
- **THEN** the scan classifies the endpoint as `realtime`, includes the batch failure as a warning, and records realtime support against the configured model

#### Scenario: Realtime unavailable but SSE works
- **WHEN** the SSE probe succeeds but all app-supported realtime WebSocket probe shapes fail
- **THEN** the scan classifies the endpoint as `batch+sse` rather than `realtime`, even if the non-streaming batch probe failed

#### Scenario: Batch-only mode still succeeds
- **WHEN** the non-streaming batch probe succeeds but SSE and realtime probes fail
- **THEN** the scan classifies the endpoint as `batch-only` and includes the higher-mode probe failures as warnings

#### Scenario: No probe path succeeds
- **WHEN** batch, SSE, and realtime probes all fail for the configured endpoint/model
- **THEN** the scan reports failure with a stable error and does not persist a successful capability classification

#### Scenario: Authentication failure
- **WHEN** the capability-scan probe is rejected because the API key is invalid or unauthorized
- **THEN** the system reports a failure with a stable authentication error and a human-readable message, and does not report success

#### Scenario: Endpoint or network failure
- **WHEN** the capability-scan probe cannot reach the endpoint or times out
- **THEN** the system reports a failure distinguishing network-unreachable / timeout from authentication failure

#### Scenario: Missing configuration
- **WHEN** the capability-scan action runs while the endpoint base URL or model is empty, or no API key is available from the Keychain or environment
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

### Requirement: Detected capability is persisted and reused
The system SHALL persist the result of the capability scan together with the configuration it was measured against, and SHALL reuse the persisted result instead of re-probing on every session. The scan SHALL run during onboarding and be available on demand; the persisted result SHALL be invalidated when the configuration it was measured against changes.

#### Scenario: Scan result persisted
- **WHEN** a capability scan completes successfully
- **THEN** the system persists the detected capability and the endpoint and model it was measured against

#### Scenario: Onboarding records capability
- **WHEN** the user completes the recognition step of onboarding with a valid endpoint, model, and credential
- **THEN** the system runs the capability scan and persists the detected capability so later sessions do not need to re-probe

#### Scenario: Persisted result reused without re-probing
- **WHEN** a voice session starts and a persisted capability exists for the current endpoint and model
- **THEN** the system uses the persisted capability to select the recognition path without performing a new scan

#### Scenario: Configuration change invalidates the persisted result
- **WHEN** the endpoint base URL, model, or credential changes
- **THEN** the persisted capability is invalidated (or marked stale) so it is not used until a new scan is run

#### Scenario: Manual re-scan
- **WHEN** the user triggers the capability scan again
- **THEN** the system re-probes and replaces the persisted capability with the new result

