# voice-capture-runtime Specification

## Purpose
Defines the runtime path from activation binding through microphone capture, session dispatch, and cancellation.

## Requirements
### Requirement: Global hotkey starts and stops capture
The system SHALL register a configured activation binding through the best available platform hotkey backend and use it to drive the voice capture session according to the configured activation mode.

#### Scenario: Push-to-talk hold
- **WHEN** activation mode is push-to-talk and the user presses and holds the registered activation binding
- **THEN** a voice session starts and recording continues until the binding is released, at which point recording stops

#### Scenario: Toggle press
- **WHEN** activation mode is toggle and the user presses the registered activation binding
- **THEN** a voice session starts recording, and a subsequent press of the binding stops recording

#### Scenario: Hotkey while a session is active
- **WHEN** the activation binding fires while a session is already in a non-idle state in a way the activation mode does not expect
- **THEN** the runtime follows the core session rules (e.g., rejects an overlapping start) and does not create a second concurrent capture

#### Scenario: Hotkey cannot be registered
- **WHEN** the configured activation binding cannot be registered by any available platform backend
- **THEN** the runtime records a diagnostic, falls back to the default registrable binding, and the application still launches

#### Scenario: Backend-agnostic activation events
- **WHEN** the platform hotkey backend observes a press or release for the configured binding
- **THEN** the runtime forwards a normalized press or release command to the capture worker without exposing platform-specific key data to the capture session state machine

#### Scenario: Synthetic input does not activate capture
- **WHEN** Nyvox-generated synthetic keyboard input is observed by a platform hotkey backend
- **THEN** the runtime ignores it for activation so text insertion cannot recursively trigger voice capture

### Requirement: Microphone capture feeds canonical audio
The system SHALL capture microphone audio and convert it to the core canonical format before buffering.

#### Scenario: Recording produces canonical audio
- **WHEN** a session is recording
- **THEN** captured device audio is converted to 16 kHz mono signed-16-bit PCM and appended to the bounded capture buffer regardless of the device's native sample rate or channel count

#### Scenario: Live audio level feedback
- **WHEN** audio is being captured during recording
- **THEN** the runtime emits throttled, drop-tolerant audio-level values derived from the captured signal so the HUD can render a live waveform

#### Scenario: Maximum duration reached
- **WHEN** recording reaches the configured maximum duration
- **THEN** the runtime stops recording as if the user ended the session

### Requirement: Capture runtime drives the HUD via session events
The system SHALL surface the live session through the existing HUD event channel rather than any mock data.

#### Scenario: Recording begins
- **WHEN** a session transitions to recording
- **THEN** the HUD window becomes visible and shows the recording state with live audio level

#### Scenario: Recording stops and segment is prepared
- **WHEN** recording stops and an audio segment is assembled
- **THEN** the session transitions to a recognizing/processing state surfaced on the HUD

#### Scenario: Cancellation from the HUD
- **WHEN** the user cancels the active session from the HUD
- **THEN** the runtime cancels the underlying core session, stops capture, and the HUD shows the cancelled state and hides

#### Scenario: No mock events
- **WHEN** the capture runtime is active
- **THEN** all HUD session events originate from the real session and captured audio, never from synthesized fixtures

### Requirement: Captured segment handoff seam
The system SHALL hand a completed capture to a recognition seam without performing recognition or text insertion in this capability.

#### Scenario: Segment ready
- **WHEN** recording stops with speech captured above the minimum duration
- **THEN** the runtime assembles an audio segment with pre/post-roll context and invokes the segment-captured handoff, recording the segment duration in diagnostics

#### Scenario: Silence only
- **WHEN** recording stops without speech above the configured thresholds
- **THEN** the runtime completes the session with an empty-input outcome and does not invoke the recognition handoff

#### Scenario: Recognition not yet wired
- **WHEN** a segment is handed off in this capability
- **THEN** the session completes with a non-error outcome indicating capture succeeded, and the HUD returns to idle without claiming that text was produced or inserted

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

### Requirement: Microphone permission and device failures are surfaced
The system SHALL handle missing microphone permission or unavailable input devices with stable errors rather than crashing or silently failing.

#### Scenario: Microphone permission missing
- **WHEN** a session starts but microphone access is not granted
- **THEN** the runtime fails the session with the stable microphone-permission error and the HUD/diagnostics make the cause visible

#### Scenario: No input device
- **WHEN** no usable input device is available when a session starts
- **THEN** the runtime fails the session with a stable device-unavailable error and does not leave a stuck recording state
