## MODIFIED Requirements

### Requirement: Developer-only local session diagnostics
The system SHALL provide a bounded local diagnostics timeline for recent voice-session metadata only when developer mode is enabled. The timeline SHALL be in-memory by default, SHALL NOT be uploaded automatically, and SHALL NOT store raw audio, API keys, full endpoint URLs, or target application text. When developer mode is enabled, the timeline MAY include the recognized/post-processed transcript text of session events for debugging; this transcript text SHALL exist only in the in-memory developer timeline, SHALL be cleared when developer mode is disabled, and SHALL NEVER be persisted to disk or uploaded. Diagnostics outside this developer timeline SHALL continue to record only whether text was present, never the transcript body.

#### Scenario: Developer mode records session metadata
- **WHEN** developer mode is enabled and a non-audio-level session event is dispatched
- **THEN** diagnostics record event kind, HUD state, sequence, text presence, sanitized endpoint host when available, stable error/message codes, dropped audio-level event count, and — only in this in-memory developer timeline — the recognized/post-processed transcript text

#### Scenario: Developer mode disabled
- **WHEN** developer mode is disabled
- **THEN** the local diagnostics timeline (including any transcript text) is cleared, no new session metadata is collected, and the Diagnostics UI does not expose the timeline

#### Scenario: Transcript text stays in the developer timeline only
- **WHEN** a session event includes transcript text
- **THEN** the transcript text appears only in the in-memory developer timeline, is never persisted to disk or uploaded, and diagnostics outside the developer timeline record only whether text was present, never the transcript body

#### Scenario: Privacy-sensitive fields omitted everywhere
- **WHEN** a session event includes raw audio, an API key, a full endpoint URL, or target application text
- **THEN** none of these are recorded in any diagnostics timeline, developer or otherwise

#### Scenario: User copies local diagnostics
- **WHEN** developer mode is enabled and the user invokes the copy action for local session diagnostics
- **THEN** the UI copies only the already-filtered local diagnostics timeline to the clipboard and does not trigger any upload or file persistence
