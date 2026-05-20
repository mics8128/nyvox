## MODIFIED Requirements

### Requirement: Voice input HUD lifecycle
The system SHALL provide a lightweight HUD/pill as the primary user interface during active voice input sessions, with the live transcript as its primary content. The HUD pill SHALL present, at most, a single compact state indicator, the live transcript text, and a cancel affordance during active capture; it SHALL NOT display the endpoint host, elapsed recording time, or other diagnostic metadata.

#### Scenario: Recording begins
- **WHEN** a voice session enters the recording state
- **THEN** the HUD becomes visible and shows a compact recording indicator (live audio level or waveform feedback) and a cancel affordance
- **AND** the HUD MUST NOT display the endpoint host or elapsed recording time

#### Scenario: Recognition begins
- **WHEN** a voice session enters the recognizing state
- **THEN** the HUD shows a recognizing/loading indicator
- **AND** the HUD MUST NOT display the endpoint host

#### Scenario: Partial transcript available
- **WHEN** streaming partial transcript text is emitted during recognition
- **THEN** the HUD displays the stable partial transcript as the primary, text-first content on a single line
- **AND** when the transcript is longer than the available width, the HUD keeps the most recently recognized text (the tail) visible and clips/fades from the leading edge rather than truncating the newest words
- **AND** the transcript is shown without exposing raw diagnostic metadata or API secrets

#### Scenario: No transcript text yet
- **WHEN** the session is in an active state (recording or recognizing) but no partial transcript text has been emitted yet
- **THEN** the HUD shows a faint, neutral state hint in place of the transcript and does not show a hard-coded sample sentence

#### Scenario: Batch-only recognition
- **WHEN** partial transcript display is disabled or the provider is classified as batch-only
- **THEN** the HUD shows a waiting/transcribing indicator without implying that live partial text is available

#### Scenario: Insertion begins
- **WHEN** final text is ready and the session enters the inserting state
- **THEN** the HUD shows that text is being inserted into the active or captured target, including target application name when safely available

#### Scenario: Session succeeds
- **WHEN** text insertion or clipboard output succeeds
- **THEN** the HUD briefly shows the full final transcript along with whether text was inserted or copied, then returns to the idle/hidden state

#### Scenario: Session cancelled
- **WHEN** the user cancels an active voice session from the HUD or hotkey flow
- **THEN** the HUD shows a cancelled state briefly and no transcript is inserted
