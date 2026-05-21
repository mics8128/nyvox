## ADDED Requirements

### Requirement: Developer-only local session diagnostics
The system SHALL provide a bounded local diagnostics timeline for recent voice-session metadata only when developer mode is enabled. The timeline SHALL be in-memory by default, SHALL NOT be uploaded automatically, and SHALL NOT store raw audio, transcript content, API keys, full endpoint URLs, or target application text.

#### Scenario: Developer mode records session metadata
- **WHEN** developer mode is enabled and a non-audio-level session event is dispatched
- **THEN** diagnostics record privacy-safe metadata including event kind, HUD state, sequence, text presence, sanitized endpoint host when available, stable error/message codes, and dropped audio-level event count

#### Scenario: Developer mode disabled
- **WHEN** developer mode is disabled
- **THEN** the local diagnostics timeline is cleared, no new session metadata is collected, and the Diagnostics UI does not expose the timeline

#### Scenario: Privacy-sensitive fields omitted
- **WHEN** a session event includes transcript text or provider configuration data
- **THEN** the local diagnostics timeline records only whether text was present and any sanitized host already allowed for diagnostics, never the transcript body, audio, API key, full endpoint URL, or target application text

#### Scenario: User copies local diagnostics
- **WHEN** developer mode is enabled and the user invokes the copy action for local session diagnostics
- **THEN** the UI copies only the already-filtered local diagnostics timeline to the clipboard and does not trigger any upload or file persistence
