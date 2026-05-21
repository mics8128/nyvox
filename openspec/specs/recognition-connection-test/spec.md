# recognition-connection-test Specification

## Purpose
Defines the settings-side capability scan that resolves recognition endpoint support without running a full dictation session.

## Requirements
### Requirement: Test connection against the configured endpoint
The system SHALL provide a connection action that resolves the configured endpoint/model's capability and reports a stable, plain-language result without running a full dictation session. The action SHALL resolve capability two ways: a catalog model id resolves from the catalog with no probe; an unknown model id is resolved by a behavioral probe. The behavioral probe SHALL detect batch (vs a 404 realtime-only endpoint), SSE (requiring a real `text/event-stream` with delta events, so a silently ignored `stream=true` is classified as no-SSE), and realtime — where realtime SHALL be accepted only when a short paused test clip produces transcript deltas during speech, discovered by trying candidate session shapes and recording which shape streamed. The action SHALL continue probing remaining paths when one shape is incompatible and SHALL NOT infer support or failure from the model name.

#### Scenario: Known model resolves through default endpoint without probing
- **WHEN** the connection action runs for a catalog model id on the default OpenAI endpoint
- **THEN** it reports the catalog capability (supported paths and realtime session shape) in plain language without sending probe traffic

#### Scenario: Known model through custom proxy verifies transport
- **WHEN** the connection action runs for a catalog model id through a custom OpenAI-compatible proxy
- **THEN** it starts from the catalog capability but verifies endpoint-specific transport support before advertising realtime or endpoint-specific upload codecs

#### Scenario: Realtime accepted only on real streaming
- **WHEN** the behavioral probe streams a short paused test clip to the realtime endpoint for an unknown model
- **THEN** realtime is reported supported only if transcript deltas arrive during the clip, and the working session shape (`continuous` or `server-vad`) is recorded; mere WebSocket session acceptance without streamed deltas does NOT count as realtime

#### Scenario: Silently ignored stream is not SSE
- **WHEN** an endpoint accepts `stream=true` with HTTP 200 but returns a single non-streaming JSON body instead of `text/event-stream` delta events
- **THEN** the probe classifies the model as no-SSE rather than SSE-capable

#### Scenario: Realtime-only batch endpoint detected
- **WHEN** the batch `POST` for the configured model returns 404 while the realtime probe streams deltas
- **THEN** the result reports batch unsupported, realtime supported, and no batch fallback, including the batch 404 as a warning

#### Scenario: Authentication failure
- **WHEN** the connection probe is rejected because the API key is invalid or unauthorized
- **THEN** the system reports a failure with a stable authentication error and a human-readable message, and does not report success

#### Scenario: Endpoint or network failure
- **WHEN** the connection probe cannot reach the endpoint or times out
- **THEN** the system reports a failure distinguishing network-unreachable / timeout from authentication failure

#### Scenario: Missing configuration
- **WHEN** the connection action runs while the endpoint base URL or model is empty, or no API key is available from the Keychain or environment for an endpoint that requires one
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

#### Scenario: Custom endpoint edits do not auto-probe
- **WHEN** the user edits a custom endpoint base URL, model id, or API-key field
- **THEN** leaving the field persists the edited setup without automatically running the full capability probe, and the user can trigger the probe explicitly with the connection action

#### Scenario: Settings-side probe timeout
- **WHEN** a connection probe is slow because the endpoint, proxy, or realtime candidate does not respond promptly
- **THEN** the settings UI exits the in-progress state within a bounded timeout and presents a retryable timeout message instead of remaining on "connecting" indefinitely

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
