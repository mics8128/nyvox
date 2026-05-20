## MODIFIED Requirements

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
