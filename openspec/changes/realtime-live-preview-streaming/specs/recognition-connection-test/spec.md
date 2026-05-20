## MODIFIED Requirements

### Requirement: Test connection against the configured endpoint
The system SHALL provide a single capability-scan action that probes the configured OpenAI-compatible recognition endpoint using the currently saved endpoint base URL, batch model, realtime model, and API key, and reports a stable result without running a full dictation session. The scan SHALL detect the supported recognition ladder — batch, batch+SSE, and realtime (WebSocket audio append/commit) — in one action and report the highest supported mode. The scan SHALL probe the batch and SSE paths with the batch model against the multipart `/audio/transcriptions` endpoint and the realtime path with the resolved realtime model against the realtime endpoint.

#### Scenario: Successful probe
- **WHEN** the user triggers the capability-scan action and the endpoint accepts the probe requests
- **THEN** the system reports success including the detected provider capability classification (`batch-only`, `batch+sse`, or `realtime`)

#### Scenario: Realtime detected
- **WHEN** the endpoint accepts the realtime WebSocket probe (audio append + commit with a committed item and matching transcript events)
- **THEN** the scan classifies the endpoint as `realtime`

#### Scenario: Realtime probed with the realtime model
- **WHEN** the saved realtime model differs from the batch model (for example a realtime-only streaming model that is not valid on `/audio/transcriptions`)
- **THEN** the scan uses the batch model only for the batch/SSE probe and the realtime model for the realtime probe, so a realtime-only model does not cause the batch probe to fail and realtime support is recorded against the model that production sessions will use

#### Scenario: Realtime unavailable but SSE works
- **WHEN** the endpoint passes the batch/SSE probe but the realtime WebSocket probe does not complete append/commit with correlated events
- **THEN** the scan classifies the endpoint as `batch+sse` (or `batch-only` if SSE also fails) rather than `realtime`

#### Scenario: Authentication failure
- **WHEN** the capability-scan probe is rejected because the API key is invalid or unauthorized
- **THEN** the system reports a failure with a stable authentication error and a human-readable message, and does not report success

#### Scenario: Endpoint or network failure
- **WHEN** the capability-scan probe cannot reach the endpoint or times out
- **THEN** the system reports a failure distinguishing network-unreachable / timeout from authentication failure

#### Scenario: Missing configuration
- **WHEN** the capability-scan action runs while the endpoint base URL or model is empty, or no API key is available from the Keychain or environment
- **THEN** the system reports a configuration/credential-missing failure and does not attempt a network request that cannot succeed
