## MODIFIED Requirements

### Requirement: Voice activity detection gates recognition
The system SHALL use the configured capture VAD backend to decide whether a completed voice session contains enough speech to send to recognition. The supported backends SHALL include the existing energy gate and experimental WebRTC VAD modes. The selected VAD backend SHALL consume raw canonical PCM before capture cleanup or AGC can inflate non-speech. The cleanup stage SHALL still process audio before recognition.

#### Scenario: Energy backend remains default
- **WHEN** no VAD backend has been configured
- **THEN** the runtime uses the existing energy VAD gate

#### Scenario: WebRTC backend gates no-speech decision
- **WHEN** the configured VAD backend is one of the WebRTC modes
- **THEN** the runtime uses WebRTC VAD over canonical PCM frames to decide whether the session contains enough speech

#### Scenario: Cleanup remains active
- **WHEN** a WebRTC VAD backend is selected
- **THEN** captured audio still passes through the existing cleanup stage before recognition

#### Scenario: Silence-only capture is not recognized
- **WHEN** the selected VAD backend does not detect the configured minimum voiced duration
- **THEN** the runtime completes the session as silence-only and does not send audio to the recognition provider
