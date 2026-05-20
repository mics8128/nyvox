## MODIFIED Requirements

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

## ADDED Requirements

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
