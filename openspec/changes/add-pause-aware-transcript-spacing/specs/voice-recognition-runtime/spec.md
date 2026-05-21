## ADDED Requirements

### Requirement: Realtime turn segments use pause-aware spacing
The system SHALL join completed realtime turn segments using the observed pause between segment completions. Pauses shorter than the configured pause-spacing threshold SHALL preserve the existing character-aware join behavior. Pauses at or above the configured pause-spacing threshold SHALL join the two non-empty segments with exactly one ASCII space. This requirement SHALL apply only to realtime turn segment accumulation and SHALL NOT add automatic punctuation, newlines, or batch transcript changes.

#### Scenario: Short pause preserves existing join behavior
- **WHEN** a realtime session completes one turn segment and then completes the next turn segment before the pause-spacing threshold is reached
- **THEN** the runtime joins the segments using the existing character-aware join behavior

#### Scenario: Long pause inserts a space
- **WHEN** a realtime session completes one turn segment and then completes the next turn segment at or after the pause-spacing threshold
- **THEN** the runtime joins the two non-empty segments with exactly one ASCII space between them

#### Scenario: Long pause does not add punctuation
- **WHEN** a realtime segment join is triggered by a pause at or above the pause-spacing threshold
- **THEN** the runtime MUST NOT infer or insert a comma, period, question mark, newline, or other punctuation from the pause

#### Scenario: Explicit spoken punctuation remains separate
- **WHEN** the recognition result contains explicit spoken punctuation tokens handled by post-processing
- **THEN** pause-aware spacing does not disable or replace the existing spoken-punctuation conversion behavior

#### Scenario: Batch transcript unaffected
- **WHEN** a session uses a batch recognition path or receives a single final transcript from a non-realtime path
- **THEN** the pause-aware realtime segment join rule is not applied to that transcript
