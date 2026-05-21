## ADDED Requirements

### Requirement: Active-title context prompt delivery
The speech recognition engine SHALL accept an optional active-title context prompt fragment for a recognition request and SHALL send it only when active-title sharing is enabled and the provider path supports prompt fields. Batch and SSE multipart transcription SHALL include the combined recognition prompt and title context in the multipart `prompt` field. Realtime `server-vad` transcription SHALL include the combined prompt in the realtime transcription prompt field. Realtime `continuous`, `ManualCommit`, and `ManualCommitLowDelay` SHALL NOT include active-title context prompt fields and SHALL report a prompt-unsupported delivery result.

#### Scenario: Batch request includes title context
- **WHEN** active-title sharing is enabled and a batch transcription request has a saved recognition prompt and an active-title context prompt fragment
- **THEN** the engine sends both through the provider prompt field without changing the audio payload or model selection

#### Scenario: SSE request includes title context
- **WHEN** active-title sharing is enabled and an SSE transcription request has an active-title context prompt fragment
- **THEN** the engine sends the title context through the same multipart prompt field used by batch transcription while preserving `stream=true`

#### Scenario: Realtime server-vad includes title context
- **WHEN** active-title sharing is enabled and a realtime session is opened with the `server-vad` session shape and an active-title context prompt fragment is available
- **THEN** the engine sends the title context through the realtime transcription prompt field

#### Scenario: Active-title sharing disabled
- **WHEN** active-title sharing is disabled for a recognition request
- **THEN** the engine sends no active-title context prompt on any provider path, even if a title was captured locally

#### Scenario: Continuous realtime omits title context
- **WHEN** a realtime session is opened with `continuous`, `ManualCommit`, or `ManualCommitLowDelay` session shape
- **THEN** the engine omits the active-title context prompt field and records that context prompts are unsupported for that session shape

#### Scenario: gpt-realtime-whisper does not receive title context
- **WHEN** the active profile for `gpt-realtime-whisper` resolves to the continuous realtime shape
- **THEN** the engine does not send active-title context to the provider and reports `realtime-continuous-does-not-support-prompt` as the omission reason

### Requirement: Prompt composition preserves user intent
The speech recognition engine SHALL combine the saved recognition prompt and the active-title context prompt without adding task classification, app category inference, or writing instructions. The active-title fragment SHALL remain distinguishable in diagnostics from the saved recognition prompt.

#### Scenario: Saved prompt and title context combined
- **WHEN** active-title sharing is enabled and both a saved recognition prompt and active-title context are available on a prompt-compatible path
- **THEN** the provider prompt contains a neutral app-and-title context fragment (`App: <app>` / `Title: <title>`) followed by the saved recognition prompt, kept distinguishable

#### Scenario: No inferred instructions added
- **WHEN** the active title appears to identify a site, app, document, pull request, chat, issue, or code file
- **THEN** the engine does not add inferred instructions about tone, task, target app type, or output style

#### Scenario: Context prompt separate in diagnostics
- **WHEN** diagnostics are emitted for a recognition request
- **THEN** the saved recognition prompt and active-title context delivery status are distinguishable so the user can inspect what title context was sent or omitted
