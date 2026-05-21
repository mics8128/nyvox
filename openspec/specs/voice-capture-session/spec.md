# voice-capture-session Specification

## Purpose
Defines the voice capture session lifecycle, state events, audio segmentation, and cancellation behavior.

## Requirements
### Requirement: Voice session lifecycle
The system SHALL expose a voice capture session that can be started, stopped, cancelled, and observed through explicit state events.

#### Scenario: Start recording from idle
- **WHEN** the user triggers voice input while no session is active
- **THEN** the system enters the recording flow and emits state events for starting and recording

#### Scenario: Reject overlapping session
- **WHEN** the user triggers voice input while another voice session is active
- **THEN** the system rejects the new session and preserves the active session

#### Scenario: Cancel active session
- **WHEN** the user cancels an active session before final recognition completes
- **THEN** the system stops capture, discards pending text, and emits a cancelled state

### Requirement: Microphone permission and device readiness
The system SHALL verify microphone permission and input device readiness before recording audio.

#### Scenario: Permission missing
- **WHEN** microphone permission is not granted
- **THEN** the system fails the session with a permission error and does not start audio capture

#### Scenario: No input device available
- **WHEN** no usable microphone input device is available
- **THEN** the system fails the session with a device unavailable error

### Requirement: Audio buffering and segmentation
The system SHALL capture microphone audio into bounded buffers, segment speech using a replaceable voice activity detection strategy, and preserve an additional 0.35 seconds of trailing audio before final recognition handoff.

The 0.35-second value SHALL be fixed for the MVP but represented through a named runtime configuration seam so it can become user-configurable in a later change without changing lifecycle semantics.

#### Scenario: Speech segment detected
- **WHEN** the user speaks during an active recording session
- **THEN** the system produces an audio segment that includes configured pre-roll and post-roll audio

#### Scenario: Silence ends utterance
- **WHEN** voice activity detection observes silence longer than the configured threshold after speech
- **THEN** the system marks the current utterance segment ready for recognition only after preserving the required trailing audio window for that finalized utterance

#### Scenario: Final stop extends capture by configured MVP tail
- **WHEN** the user releases the push-to-talk hotkey, toggles recording off, or the session reaches any normal finalization signal after speech
- **THEN** the system continues capturing microphone audio for exactly 0.35 additional seconds before assembling and submitting the final audio segment for recognition

### Requirement: Capture safety limits
The system SHALL enforce minimum and maximum recording limits to prevent accidental empty input and runaway capture.

#### Scenario: Too short recording
- **WHEN** the user stops recording before the minimum duration is reached
- **THEN** the system returns an empty-input result and does not run speech recognition

#### Scenario: Maximum duration reached
- **WHEN** an active recording reaches the configured maximum duration
- **THEN** the system automatically stops capture and finalizes the session

### Requirement: Captured audio format normalization
The system SHALL deliver captured audio to the recognition layer as 16 kHz mono signed 16-bit PCM regardless of the microphone's native sample rate or channel count.

#### Scenario: Native sample rate differs from 16 kHz
- **WHEN** the microphone captures audio at a sample rate other than 16 kHz
- **THEN** the capture session resamples the audio to 16 kHz mono int16 before submitting it for recognition

#### Scenario: Multi-channel input
- **WHEN** the microphone provides multiple channels
- **THEN** the capture session downmixes the channels to mono before recognition

### Requirement: Hotkey permission and self-window focus
The system SHALL only start a voice session when the platform allows global hotkey delivery and SHALL never insert recognized text into Nyvox's own settings or diagnostics windows.

#### Scenario: Global hotkey permission missing
- **WHEN** the operating system has not granted Nyvox the permission required to receive global hotkeys
- **THEN** the system fails the session with a hotkey permission error and surfaces remediation metadata

#### Scenario: Hotkey triggered while Nyvox window is focused
- **WHEN** the user triggers the voice hotkey while Nyvox's own settings or diagnostics window has keyboard focus
- **THEN** the system still captures and recognizes audio but routes the final transcript to the clipboard with a notification instead of injecting into Nyvox's own input fields

### Requirement: Network reachability gating
The system SHALL detect that the configured recognition endpoint is unreachable before sending audio and SHALL preserve the captured buffer for retry instead of discarding it silently.

#### Scenario: Endpoint unreachable before send
- **WHEN** the recognition endpoint cannot be reached at the moment recognition would start
- **THEN** the system fails the session with a network unreachable error and keeps the captured audio buffer available for an immediate retry within the same session lifetime

#### Scenario: Connection lost mid-recognition
- **WHEN** the connection to the recognition endpoint fails after audio has been sent
- **THEN** the system marks the session failed with a stable network error code and exposes any partial transcript already received to the UI

### Requirement: Hotkey activation mode
The system SHALL support a configurable hotkey activation mode of either push-to-talk (hold-to-talk) or toggle (press-to-start / press-to-stop) and SHALL apply the selected mode consistently within a single session.

#### Scenario: Push-to-talk press starts session
- **WHEN** activation mode is push-to-talk and the user presses the configured hotkey
- **THEN** the system enters the recording state and continues capturing audio while the hotkey remains held

#### Scenario: Push-to-talk release stops session
- **WHEN** activation mode is push-to-talk and the user releases the held hotkey while recording
- **THEN** the system applies the required 0.35-second final capture tail, stops capture, transitions to the recognizing state, and does not re-enter recording until the next press

#### Scenario: Toggle press starts session
- **WHEN** activation mode is toggle and the user presses the configured hotkey from idle
- **THEN** the system enters the recording state and ignores hotkey release events

#### Scenario: Toggle press stops session
- **WHEN** activation mode is toggle and the user presses the configured hotkey while recording
- **THEN** the system applies the required 0.35-second final capture tail, stops capture, and transitions to the recognizing state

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
- **THEN** the system applies the required 0.35-second final capture tail, submits all captured utterance segments for recognition, and does not wait for additional VAD silence beyond that tail window

#### Scenario: VAD silence in toggle mode
- **WHEN** activation mode is toggle and VAD reports prolonged silence beyond the configured threshold
- **THEN** the system finalizes the current segment for recognition while remaining in the recording state until the user toggles off or the maximum duration is reached

### Requirement: Capture session event stream
The system SHALL expose a single ordered event stream from the capture session that downstream consumers SHALL use to render UI state and collect diagnostics.

#### Scenario: State transition event
- **WHEN** the session transitions between any two states in its lifecycle
- **THEN** the session emits a state transition event identifying the previous and next states with a monotonically increasing event sequence number

#### Scenario: Audio level sample event
- **WHEN** the session is in the recording state
- **THEN** the session emits periodic audio level events at a configured cadence carrying a normalized level magnitude and a capture timestamp, without exposing raw PCM samples on the event stream

#### Scenario: Utterance segment ready event
- **WHEN** the session finalizes an utterance segment for recognition
- **THEN** the session emits a segment-ready event carrying segment duration and sequence index, but not raw audio bytes

#### Scenario: Event consumer slow or disconnected
- **WHEN** an event consumer cannot keep up with the emission rate
- **THEN** the session drops audio level events first while preserving every state transition and segment-ready event, and records the drop count in diagnostics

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

### Requirement: Terminal-state recovery to idle
The system SHALL return the session state machine to idle after every terminal state so that subsequent hotkey activations always start cleanly.

#### Scenario: Failed session resets
- **WHEN** the session has entered the failed state and the UI has consumed the failure event
- **THEN** the system releases capture resources, clears in-memory audio buffers except those explicitly preserved for an in-session retry, and returns to idle within a bounded reset window

#### Scenario: Cancelled session resets
- **WHEN** the session has entered the cancelled state
- **THEN** the system releases capture resources, discards any pending audio buffers, and returns to idle within a bounded reset window

#### Scenario: Reset window exceeded
- **WHEN** the bounded reset window elapses before resources have been released
- **THEN** the system forces resource release, records a stable reset-timeout error in diagnostics, and returns to idle

#### Scenario: Hotkey pressed during reset
- **WHEN** the user presses the activation hotkey while the session is still resetting from a terminal state
- **THEN** the system rejects the new activation with a transient busy error and emits a diagnostic event without leaving residual state
