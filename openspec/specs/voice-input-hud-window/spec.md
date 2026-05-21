# voice-input-hud-window Specification

## Purpose
Defines the dedicated floating HUD window, its lifecycle, positioning, focus behavior, and live session event rendering.

## Requirements
### Requirement: HUD lives in a dedicated floating window
The system SHALL render the voice input HUD inside its own Tauri window, separate from the settings/main window, so that the HUD can appear above the user's active application regardless of whether the settings window is open, closed, minimized, or focused.

#### Scenario: Application launched with settings window only
- **WHEN** the Nyvox application is launched and no voice session is active
- **THEN** only the settings window is created or shown; no HUD window is visible to the user

#### Scenario: HUD never embedded inside settings window
- **WHEN** the settings window is rendered for any reason
- **THEN** the settings window MUST NOT contain HUD-state controls, waveform visualizations, partial-transcript text areas, or any region whose content depends on live voice session state

#### Scenario: Settings window closed but app still running
- **WHEN** the user closes the settings window while the app remains running in the background
- **THEN** the HUD window continues to be available for subsequent voice sessions and shows on the next hotkey activation without requiring the settings window to be reopened

### Requirement: HUD window has overlay properties
The HUD window SHALL be configured as a lightweight, compact, and mini overlay rather than a standard application window, occupying minimal screen space to prevent visual distraction. It SHALL appear on the display the user is working on and remain visible above other applications, including their full-screen Spaces.

#### Scenario: HUD window chrome and behavior
- **WHEN** the HUD window is created
- **THEN** it is borderless (no title bar, no traffic-light controls), non-resizable, transparent-capable, always-on-top, visible across all workspaces (so it floats over full-screen apps on macOS), and excluded from the macOS Dock and application switcher (and from the Windows taskbar/Alt-Tab list on future Windows builds)

#### Scenario: HUD does not steal focus
- **WHEN** the HUD window becomes visible during a voice session
- **THEN** the user's previously active application retains keyboard focus so that subsequent text insertion targets the correct window

#### Scenario: HUD positioned on the active display
- **WHEN** the HUD window is shown
- **THEN** it is positioned on the display that contains the cursor (the active screen) at a configured anchor (default: bottom-center, with a small margin from the screen edge), rather than only on the primary display or the display it was created on, and does not cover the caret or center of the active document by default

### Requirement: HUD visibility is driven by session lifecycle
The system SHALL show the HUD window only while a voice session is in a state that requires user feedback, and SHALL hide it on terminal states.

#### Scenario: Hotkey starts a session
- **WHEN** the configured hotkey activates a voice session and the session transitions to `recording`
- **THEN** the HUD window becomes visible within the same UI frame and shows the recording state

#### Scenario: Session progresses through recognizing and inserting
- **WHEN** the session transitions through `recognizing`, partial-transcript emission, and `inserting`
- **THEN** the HUD window updates in place to reflect each state without being recreated or losing its on-screen position

#### Scenario: Successful session ends
- **WHEN** the session reaches the `success`/completed terminal state and the post-success toast (if any) finishes
- **THEN** the HUD window is hidden again within a bounded delay and remains hidden until the next session

#### Scenario: Session cancelled
- **WHEN** the session is cancelled by the user or by self-window-focus rejection
- **THEN** the HUD window briefly indicates the cancelled state and is then hidden

#### Scenario: Session fails with preserved text
- **WHEN** the session fails after producing final or partial text
- **THEN** the HUD window remains visible and displays the failure recovery surface (preserved text plus copy/retry/close actions) until the user dismisses it

#### Scenario: Session fails with no useful output
- **WHEN** the session fails or completes with empty input and no preserved text
- **THEN** the HUD window shows a brief non-error notice and is then hidden automatically

### Requirement: HUD reflects only real session state
The HUD window SHALL render content sourced exclusively from real session events emitted by the voice capture pipeline.

#### Scenario: No mock or preview affordances
- **WHEN** the HUD window is built and shipped
- **THEN** it MUST NOT expose buttons, toggles, or developer affordances that synthesize a HUD state without an underlying session (e.g., "Preview recording", "Preview rate limit", "Preview recovery")

#### Scenario: No placeholder transcript text
- **WHEN** the HUD is in a state that displays transcript text (partial or final)
- **THEN** the displayed text comes from session-emitted partial/final transcript payloads; when no transcript exists yet, the HUD shows a neutral state indicator rather than a hard-coded sample sentence

#### Scenario: Mock session-event command removed
- **WHEN** the HUD's frontend code is inspected
- **THEN** it MUST NOT invoke any Tauri command whose sole purpose is to return mock/fake session events for UI demonstration

### Requirement: HUD respects self-window targeting rules
The HUD window SHALL coordinate with the existing self-window-focus rejection rule so that the HUD never causes Nyvox to insert into its own UI.

#### Scenario: Hotkey pressed while settings window is focused
- **WHEN** the hotkey is pressed while the Nyvox settings window holds keyboard focus
- **THEN** the session lifecycle's self-window-focus rejection still applies, and the HUD either is not shown or is shown only long enough to surface the rejection notice — the HUD MUST NOT lead to text being inserted back into the settings window

#### Scenario: HUD window itself never becomes the insertion target
- **WHEN** insertion is attempted at the end of a session
- **THEN** the HUD window is excluded from candidate insertion targets even though it may be the topmost window on screen

### Requirement: Modular HUD visual architecture
The system SHALL support a modular HUD architecture that separates HUD state transition/event handling from the visual layout rendering, allowing visual layouts or themes to be cleanly registered and swapped.

#### Scenario: Swapping HUD visual components
- **WHEN** the HUD UI is rendered
- **THEN** it delegating rendering to the active registered layout component (e.g., standard mini-pill) which receives the unified HUD state payload without having to implement Tauri event listener logic

### Requirement: Session listening start/stop audio cue
The system SHALL emit a short audio cue when a dictation session starts listening and another when it stops listening (entering recognition or ending on silence), so the user knows the listening state without watching the HUD. The cue SHALL fire only on real session state transitions, not on continuous audio-level or partial-transcript updates.

#### Scenario: Start cue on capture begin
- **WHEN** a capture session transitions into the recording state
- **THEN** the system plays a short start cue

#### Scenario: Stop cue when listening ends
- **WHEN** the session stops listening (transitions into recognition, or ends on a silence-only outcome)
- **THEN** the system plays a short stop cue

#### Scenario: Cue does not repeat during capture
- **WHEN** continuous audio-level or partial-transcript events are dispatched while recording
- **THEN** no additional start/stop cue is played for those events
