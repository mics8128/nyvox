# recognition-endpoint-profile Specification

## Purpose
Defines recognition model catalog and endpoint profile behavior used to select batch, SSE, and realtime recognition paths.

## Requirements
### Requirement: Built-in recognition model catalog
The system SHALL ship a built-in catalog of known OpenAI transcription models, where each entry records its supported recognition paths (batch, SSE, realtime), the realtime session shape that actually streams (`continuous` or `server-vad`), whether a batch fallback path exists, and curated speed/quality hints. The catalog SHALL be the authoritative model capability source for known ids on the default OpenAI endpoint; custom OpenAI-compatible endpoints may require endpoint-specific transport verification before a path is advertised.

#### Scenario: Known model resolved from catalog
- **WHEN** the selected model id matches a catalog entry on the default OpenAI endpoint
- **THEN** the system uses the catalog's supported paths and realtime session shape to drive selection and runtime without performing a behavioral probe

#### Scenario: Realtime-only model marked without batch fallback
- **WHEN** the catalog describes a realtime-only model (e.g. `gpt-realtime-whisper`, which returns 404 on the batch endpoint)
- **THEN** the entry marks batch and SSE as unsupported, realtime session shape as `continuous`, and has-batch-fallback as false

#### Scenario: No-SSE model marked
- **WHEN** the catalog describes `whisper-1` (whose `stream=true` request is silently ignored)
- **THEN** the entry marks batch supported, SSE unsupported, and realtime session shape as `server-vad`

#### Scenario: Catalog provides selection labels
- **WHEN** a model is shown for selection
- **THEN** the catalog supplies its speed and streaming-tier labels so the choice communicates the resulting experience

### Requirement: Model selection differs by endpoint kind
For the default OpenAI endpoint, the system SHALL present the model as a dropdown listing only built-in-catalog models confirmed available via `GET /v1/models`, filtering out non-catalog (unrelated) models, each annotated with its speed and streaming tier. For a custom endpoint, the system SHALL accept the model as a manually entered free-text id and SHALL NOT drive the choice from `GET /v1/models`. In both cases, capability for the selected/typed id is resolved by catalog lookup when it matches a known id, otherwise by behavioral probe.

#### Scenario: OpenAI dropdown filtered to catalog
- **WHEN** the default OpenAI endpoint's `GET /v1/models` succeeds
- **THEN** the model dropdown lists only the catalog models present in the returned ids, each annotated from catalog metadata, defaulting to the recommended catalog model

#### Scenario: Unrelated OpenAI models excluded
- **WHEN** `GET /v1/models` returns ids that are not transcription/realtime catalog models (e.g. chat, embedding, or image models)
- **THEN** those ids are filtered out of the model dropdown rather than offered as choices

#### Scenario: Custom endpoint uses manual model entry
- **WHEN** the endpoint is a custom endpoint
- **THEN** the model is entered as free text and the system does not populate a discovery-driven dropdown from `GET /v1/models`

#### Scenario: Typed model resolved by identity then probe
- **WHEN** a model id is selected or typed
- **THEN** its capability is resolved from the catalog when the id is known, otherwise by behavioral probe

#### Scenario: Saved model not available switches to the recommended one
- **WHEN** setup discovers the account's models for the default OpenAI endpoint and the currently saved model is not among them
- **THEN** the system selects the recommended discovered model before resolving, so a profile is never persisted (and reported as connected) for a model the account cannot actually use

### Requirement: Two-layer capability resolution
The system SHALL resolve an endpoint/model's capability by identity first and behavior second: a model id matching the catalog resolves model capability from the catalog, while custom OpenAI-compatible endpoints verify endpoint-specific transport support before advertising paths that depend on proxy behavior; unknown model ids trigger the behavioral probe.

#### Scenario: Known id resolves with zero probe on default endpoint
- **WHEN** capability is needed for a catalog model id on the default OpenAI endpoint
- **THEN** the system uses the catalog entry and performs no batch/SSE/realtime probe

#### Scenario: Known id via custom proxy verifies transport
- **WHEN** a catalog model id is served through a user-configured custom endpoint
- **THEN** the system uses the catalog for model capability but verifies endpoint-specific transport support such as upload codec acceptance and realtime WebSocket availability before persisting the profile

#### Scenario: Unknown id triggers behavioral probe
- **WHEN** capability is needed for a model id absent from the catalog
- **THEN** the system runs the behavioral probe and persists the resulting profile

### Requirement: Persisted endpoint profile
The system SHALL persist an endpoint profile recording the supported paths (batch, SSE, realtime), the working realtime session shape, whether a batch fallback path is available, and the endpoint/model it was measured against; and SHALL treat the profile as stale when that endpoint or model changes.

#### Scenario: Profile persisted with shape and fallback flag
- **WHEN** capability resolution completes for an endpoint/model
- **THEN** the system persists supported paths, the realtime session shape, batch-fallback availability, and the endpoint and model the profile was measured against

#### Scenario: Profile invalidated on configuration change
- **WHEN** the endpoint base URL or model changes from what the profile was measured against
- **THEN** the persisted profile is treated as stale and is re-resolved before it is used to drive a session

#### Scenario: Fresh profile reused without re-resolving
- **WHEN** a session starts and a fresh profile exists for the current endpoint and model
- **THEN** the system uses the profile to pick the path and realtime session shape without re-resolving

### Requirement: Recognition path selection contract
The system SHALL choose a session's recognition path from the persisted profile and a persisted user path preference. The preference SHALL be offered only when the profile proves more than one path streams well, SHALL list only proven paths, and SHALL default to the robust batch+SSE path; the realtime option SHALL be applied with the profile's recorded session shape.

#### Scenario: Multiple proven paths offer a choice
- **WHEN** the profile proves both batch+SSE and realtime stream well for the selected model
- **THEN** the system offers a path preference whose options are only those proven paths and whose default is batch+SSE

#### Scenario: Single proven path hides the choice
- **WHEN** the profile proves exactly one usable path
- **THEN** the system does not present a path-preference control and uses that path

#### Scenario: Realtime preference applies the recorded shape
- **WHEN** the user prefers realtime and the profile's realtime path is proven
- **THEN** the runtime opens the realtime session using the profile's recorded session shape

### Requirement: Batch-fallback model for realtime-only selections
When the selected model has no batch path, the system SHALL require a separate batch-fallback model so a dropped realtime session can still recover, defaulting that fallback to a fast catalog transcription model.

#### Scenario: Realtime-only selection surfaces a fallback model
- **WHEN** the user selects a model whose profile has no batch fallback
- **THEN** the system surfaces a batch-fallback model choice defaulting to `gpt-4o-mini-transcribe`

#### Scenario: Fallback model used on realtime failure
- **WHEN** a realtime session using a realtime-only model fails recoverably mid-session
- **THEN** the system recognizes the buffered audio over the batch path using the configured fallback model rather than failing silently
