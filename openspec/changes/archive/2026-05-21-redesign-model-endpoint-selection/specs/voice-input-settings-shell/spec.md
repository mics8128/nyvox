## MODIFIED Requirements

### Requirement: User-editable recognition setup
The settings shell and onboarding wizard SHALL let an ordinary user set up recognition by providing only an API key on the happy path, with everything else defaulted or auto-detected. Entering the key SHALL reactively validate it and discover models via `GET /v1/models`, the model SHALL be chosen from a catalog-backed dropdown, the connection result SHALL be shown in plain language, and a custom endpoint SHALL be reachable via a lightweight toggle rather than buried. When more than one recognition path is proven, the shell SHALL expose an experience path preference; when the selected model is realtime-only, the shell SHALL expose a batch-fallback model choice.

#### Scenario: API key drives reactive validation and discovery
- **WHEN** the user enters or changes the API key
- **THEN** the system reactively validates it and runs `GET /v1/models` (one call covering auth, reachability, and discovery), surfacing a live status and a plain-language result without requiring a separate save-then-scan sequence

#### Scenario: OpenAI model chosen from a filtered dropdown
- **WHEN** discovery succeeds for the default OpenAI endpoint
- **THEN** the model is selected from a dropdown listing only catalog models present at the endpoint (unrelated models filtered out), each entry showing its speed and streaming tier, defaulting to the recommended model

#### Scenario: Plain-language connection result
- **WHEN** capability resolution completes
- **THEN** the result is presented as an experience (for example "已連線 · 穩定模式可用" or "金鑰無效") rather than a raw capability code

#### Scenario: Custom endpoint via a lightweight toggle
- **WHEN** the user switches the OpenAI / custom-endpoint toggle to custom
- **THEN** the endpoint URL and an optional API key become editable, the model is entered manually as free text (no discovery-driven dropdown), capability is still resolved automatically, and a known catalog model id served through the custom endpoint stays on the catalog fast path

#### Scenario: Path preference shown only when more than one path is proven
- **WHEN** the resolved profile proves both batch+SSE and realtime stream well
- **THEN** the shell offers an experience path preference whose options include only the proven paths and whose default is the robust path

#### Scenario: Fallback model shown for realtime-only models
- **WHEN** the selected model has no batch path
- **THEN** the shell exposes a batch-fallback model choice defaulting to a fast catalog model

#### Scenario: Saving an API key
- **WHEN** the user enters an API key
- **THEN** the key is written to the OS Keychain by the backend, the credential-present state becomes true, and the plaintext key is never returned to the frontend or shown in the UI

#### Scenario: API key field never prefilled
- **WHEN** the recognition setup is shown and a key is already stored
- **THEN** the API key input is empty with an indicator that a key is already saved, and typing a new value replaces the stored key while leaving it blank keeps the existing key

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the same reactive recognition setup is available so setup does not depend on environment variables
