## ADDED Requirements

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
The system SHALL capture microphone audio into bounded buffers and segment speech using a replaceable voice activity detection strategy.

#### Scenario: Speech segment detected
- **WHEN** the user speaks during an active recording session
- **THEN** the system produces an audio segment that includes configured pre-roll and post-roll audio

#### Scenario: Silence ends utterance
- **WHEN** voice activity detection observes silence longer than the configured threshold after speech
- **THEN** the system marks the current utterance segment ready for recognition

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
