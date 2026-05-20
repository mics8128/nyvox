## MODIFIED Requirements

### Requirement: HUD window has overlay properties
The HUD window SHALL be configured as a lightweight, compact, and mini overlay rather than a standard application window, occupying minimal screen space to prevent visual distraction.

#### Scenario: HUD window chrome and behavior
- **WHEN** the HUD window is created
- **THEN** it is borderless (no title bar, no traffic-light controls), non-resizable, transparent-capable, always-on-top, and excluded from the macOS Dock and application switcher (and from the Windows taskbar/Alt-Tab list on future Windows builds)

#### Scenario: HUD does not steal focus
- **WHEN** the HUD window becomes visible during a voice session
- **THEN** the user's previously active application retains keyboard focus so that subsequent text insertion targets the correct window

#### Scenario: HUD positioned for visibility without blocking input
- **WHEN** the HUD window is shown
- **THEN** it is positioned on the active screen at a configured anchor (default: bottom-center, with a small margin from the screen edge) and does not cover the caret or center of the active document by default

## ADDED Requirements

### Requirement: Modular HUD visual architecture
The system SHALL support a modular HUD architecture that separates HUD state transition/event handling from the visual layout rendering, allowing visual layouts or themes to be cleanly registered and swapped.

#### Scenario: Swapping HUD visual components
- **WHEN** the HUD UI is rendered
- **THEN** it delegating rendering to the active registered layout component (e.g., standard mini-pill) which receives the unified HUD state payload without having to implement Tauri event listener logic
