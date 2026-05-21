## MODIFIED Requirements

### Requirement: Silence-only short-circuit
The system SHALL avoid sending audio to the recognition engine when the captured audio contains no detectable speech. The speech/silence decision SHALL be computed from the raw captured signal — before any capture-time gain such as AGC — and SHALL be based on the total duration of voiced analysis windows (windows whose energy is at or above the configured threshold) reaching the configured minimum speech duration, rather than on a single loudest window or the whole-segment mean. Leading/trailing silence and mid-utterance pauses are excluded because only voiced windows are counted, so quiet or sparse speech is not discarded, while a lone transient (a click, bump, lip-smack, or breath) does not by itself qualify as speech.

#### Scenario: Entire capture is silence
- **WHEN** the session ends and the accumulated voiced-window duration does not reach the configured minimum speech duration
- **THEN** the system completes the session with an empty-input result, does not invoke the recognition engine, and records the silence short-circuit in diagnostics

#### Scenario: Quiet or sparse speech is not discarded
- **WHEN** the captured audio contains quiet or sparse speech whose voiced windows — though surrounded by leading/trailing silence or pauses — together reach the configured minimum speech duration
- **THEN** the system treats the capture as speech and proceeds to recognition rather than short-circuiting as silence

#### Scenario: Brief transient is not sent to recognition
- **WHEN** the only above-threshold audio is a brief transient (a click, bump, lip-smack, or breath) whose total voiced duration is below the configured minimum
- **THEN** the system completes the session with an empty-input result and does not invoke the recognition engine, so a configured prompt is not echoed back as a transcript

#### Scenario: Decision uses the raw pre-gain signal
- **WHEN** capture-time gain (AGC) would boost quiet non-speech above the energy threshold in the cleaned signal
- **THEN** the speech/silence decision still uses the raw pre-gain signal, so a near-silent take short-circuits as silence regardless of the applied gain

#### Scenario: Capture below minimum duration
- **WHEN** the captured audio does not reach the configured minimum duration
- **THEN** the system completes the session with an empty-input result and does not invoke the recognition engine
