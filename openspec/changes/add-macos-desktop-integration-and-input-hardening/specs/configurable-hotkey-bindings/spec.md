## ADDED Requirements

### Requirement: macOS ordinary chord capture
The system SHALL support capture, validation, persistence, and re-registration of ordinary macOS activation chords from onboarding and settings.

#### Scenario: Capture macOS ordinary chord
- **WHEN** a macOS user starts hotkey capture and presses an ordinary supported chord such as Command+Shift+Space or Control+Option+Space
- **THEN** Nyvox records the candidate, normalizes it to the stored binding model, and displays a readable label before saving

#### Scenario: Save macOS ordinary chord
- **WHEN** the user confirms a valid macOS ordinary chord
- **THEN** Nyvox persists the binding, unregisters the previous activation binding, registers the new binding, and reports the new active binding in diagnostics

#### Scenario: Save macOS right-side modifier
- **WHEN** the user confirms a valid macOS bare right-side modifier such as right Command
- **THEN** Nyvox persists the binding, unregisters the previous activation binding, registers it through the macOS low-level activation module, and reports the new active binding in diagnostics

#### Scenario: Activate macOS right-side modifier
- **WHEN** the saved macOS activation binding is a bare right-side modifier and the user presses it
- **THEN** Nyvox starts or stops the voice capture according to the configured activation mode without using the Windows low-level hook

#### Scenario: Reject unsupported macOS special key
- **WHEN** the user captures a key that the macOS capture path cannot observe or Nyvox cannot safely register
- **THEN** Nyvox leaves the saved binding unchanged and shows a remediation message that the key is unsupported on this platform

#### Scenario: Reset macOS hotkey
- **WHEN** the user resets the activation binding on macOS
- **THEN** Nyvox restores the macOS default binding and re-registers it with the standard shortcut backend

### Requirement: macOS hotkey registration respects pause state
The hotkey backend SHALL coordinate with the macOS listening pause state.

#### Scenario: Hotkey pressed while paused
- **WHEN** listening is paused and the user presses the configured hotkey
- **THEN** Nyvox does not start a capture session and does not unregister or forget the configured binding

#### Scenario: Resume preserves binding
- **WHEN** the user resumes listening after a pause
- **THEN** the previously configured binding remains active without requiring the user to save it again

### Requirement: Platform-specific hotkey modules
The system SHALL keep hotkey capture and activation registration in platform-specific modules rather than mixing macOS and Windows behavior in common flow code.

#### Scenario: macOS capture strategy
- **WHEN** the user starts hotkey capture on macOS
- **THEN** the macOS hotkey module reports the WebView capture strategy for ordinary chords, maps Command to the product's cross-platform command/control binding token, and does not use Windows low-level hook behavior

#### Scenario: Windows capture strategy
- **WHEN** the user starts hotkey capture on Windows
- **THEN** the Windows hotkey module owns native low-level capture and activation registration, preserving Windows-specific low-level bindings without consuming macOS WebView Command/right-modifier logic

#### Scenario: Common hotkey flow
- **WHEN** common settings or onboarding code needs to capture or register a hotkey
- **THEN** it consumes platform module strategy/results and does not branch directly on macOS versus Windows implementation details
