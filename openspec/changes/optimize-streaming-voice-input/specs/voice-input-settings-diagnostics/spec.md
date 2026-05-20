## ADDED Requirements

### Requirement: Saved-configuration streaming API test
The settings diagnostics UI SHALL expose an explicit test action that validates real streaming recognition using the saved Nyvox recognition settings and stored API key.

#### Scenario: Streaming test action shown
- **WHEN** diagnostics or recognition setup is shown and a saved endpoint/model exists
- **THEN** the UI offers a clearly labeled live streaming API test that states it will contact the configured provider using the stored credential

#### Scenario: Streaming test succeeds
- **WHEN** the user runs the live streaming API test and the provider returns valid streaming events and a completed result
- **THEN** diagnostics show realtime streaming as verified for the saved configuration when realtime audio append/commit and committed-item correlation succeed, including sanitized endpoint host, realtime endpoint host, model, realtime model mapping, event counts, and timing summary

#### Scenario: Streaming test fails
- **WHEN** the live streaming API test fails because of missing credentials, network failure, authentication, timeout, provider incompatibility, or batch-only behavior
- **THEN** diagnostics show a stable failure category and remediation hint without exposing the API key, raw audio, or transcript body

#### Scenario: Provider supports only batch SSE
- **WHEN** the saved configuration supports multipart SSE but not realtime audio append and commit
- **THEN** diagnostics classify it as `batch+sse` and explain that optimized realtime voice input is unavailable until a realtime-capable model/provider is configured

#### Scenario: Default diagnostics refresh
- **WHEN** the diagnostics panel refreshes automatically or the app starts normally
- **THEN** it MUST NOT run the live streaming API test unless the user explicitly starts it
