## MODIFIED Requirements

### Requirement: Audio buffering and segmentation
The system SHALL capture microphone audio into bounded buffers, segment speech using a replaceable voice activity detection strategy, and preserve an additional 1.2 seconds of trailing audio before final recognition handoff.

The 1.2-second value SHALL be fixed for the MVP but represented through a named runtime configuration seam so it can become user-configurable in a later change without changing lifecycle semantics.

#### Scenario: Speech segment detected
- **WHEN** the user speaks during an active recording session
- **THEN** the system produces an audio segment that includes configured pre-roll and post-roll audio

#### Scenario: Silence ends utterance
- **WHEN** voice activity detection observes silence longer than the configured threshold after speech
- **THEN** the system marks the current utterance segment ready for recognition only after preserving the required trailing audio window for that finalized utterance

#### Scenario: Final stop extends capture by configured MVP tail
- **WHEN** the user releases the push-to-talk hotkey, toggles recording off, or the session reaches any normal finalization signal after speech
- **THEN** the system continues capturing microphone audio for exactly 1.2 additional seconds before assembling and submitting the final audio segment for recognition

### Requirement: Hotkey activation mode
The system SHALL support a configurable hotkey activation mode of either push-to-talk (hold-to-talk) or toggle (press-to-start / press-to-stop) and SHALL apply the selected mode consistently within a single session.

#### Scenario: Push-to-talk press starts session
- **WHEN** activation mode is push-to-talk and the user presses the configured hotkey
- **THEN** the system enters the recording state and continues capturing audio while the hotkey remains held

#### Scenario: Push-to-talk release stops session
- **WHEN** activation mode is push-to-talk and the user releases the held hotkey while recording
- **THEN** the system applies the required 1.2-second final capture tail, stops capture, transitions to the recognizing state, and does not re-enter recording until the next press

#### Scenario: Toggle press starts session
- **WHEN** activation mode is toggle and the user presses the configured hotkey from idle
- **THEN** the system enters the recording state and ignores hotkey release events

#### Scenario: Toggle press stops session
- **WHEN** activation mode is toggle and the user presses the configured hotkey while recording
- **THEN** the system applies the required 1.2-second final capture tail, stops capture, and transitions to the recognizing state

#### Scenario: Activation mode change mid-session
- **WHEN** the user changes activation mode while a session is active
- **THEN** the current session completes using the mode it started with and the new mode applies only to subsequent sessions

### Requirement: VAD and hotkey precedence
The system SHALL define a deterministic precedence between voice activity detection and hotkey-driven stop signals so that captured audio is not lost when both fire.

#### Scenario: VAD detects silence while push-to-talk hotkey is held
- **WHEN** activation mode is push-to-talk, the hotkey is still held, and VAD reports an end-of-utterance silence
- **THEN** the system marks the current utterance segment as ready but remains in the recording state until the hotkey is released, accumulating subsequent speech as new utterance segments within the same session

#### Scenario: Hotkey release before VAD finalization in push-to-talk
- **WHEN** activation mode is push-to-talk and the user releases the hotkey while speech is ongoing
- **THEN** the system applies the required 1.2-second final capture tail, submits all captured utterance segments for recognition, and does not wait for additional VAD silence beyond that tail window

#### Scenario: VAD silence in toggle mode
- **WHEN** activation mode is toggle and VAD reports prolonged silence beyond the configured threshold
- **THEN** the system finalizes the current segment for recognition while remaining in the recording state until the user toggles off or the maximum duration is reached
