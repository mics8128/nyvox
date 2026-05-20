## MODIFIED Requirements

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
