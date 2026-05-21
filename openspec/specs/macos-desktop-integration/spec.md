# macos-desktop-integration Specification

## Purpose
Defines macOS desktop behavior for background operation, menu bar presence, permission readiness, and insertion hardening.

## Requirements
### Requirement: macOS menu bar presence
The system SHALL expose a macOS menu bar status item while Nyvox is running in the background.

#### Scenario: Settings window hidden
- **WHEN** the user closes the settings window on macOS
- **THEN** the Nyvox process remains running, the voice activation listener remains available unless paused, the Dock icon is hidden, and a menu bar status item remains visible as the primary entrypoint

#### Scenario: Open settings from menu bar
- **WHEN** the user chooses Open Settings from the menu bar status item
- **THEN** the settings window is shown and focused with the current persisted settings and diagnostics state, and the app restores normal foreground window presence while settings is visible

#### Scenario: Minimal menu bar actions
- **WHEN** the user opens the menu bar status item menu
- **THEN** the menu contains Open Settings, Start at Login with checked state, Pause Listening with checked state, and Quit, without separate Resume or Re-run Setup items

#### Scenario: Quit from menu bar
- **WHEN** the user chooses Quit from the menu bar status item
- **THEN** Nyvox unregisters background listeners, hides the HUD, closes realtime warm resources, and exits the process

### Requirement: Listening pause toggle
The system SHALL let the user pause and resume voice activation from the macOS menu bar without quitting Nyvox.

#### Scenario: Pause listening
- **WHEN** the user checks Pause Listening from the menu bar status item
- **THEN** new hotkey activations are ignored or rejected with a non-error paused state, and the menu bar state changes to show that listening is paused

#### Scenario: Resume listening
- **WHEN** the user unchecks Pause Listening after pausing
- **THEN** the configured hotkey listener is active again and subsequent hotkey activations can start voice sessions

#### Scenario: Pause persists only while process is running
- **WHEN** listening is paused and the settings window is hidden or reopened
- **THEN** the pause state remains consistent between the menu bar and settings UI until Nyvox exits

#### Scenario: Pause resets after restart
- **WHEN** Nyvox starts after a process restart
- **THEN** Pause Listening is unchecked and new hotkey activations are allowed unless another runtime gate blocks them

### Requirement: Launch at login
The system SHALL provide a macOS launch-at-login setting backed by the platform autostart mechanism.

#### Scenario: Enable launch at login
- **WHEN** the user enables Launch at Login in settings or checks Start at Login in the menu bar status item
- **THEN** Nyvox registers itself with the macOS login startup mechanism and reports the enabled state after the backend confirms it

#### Scenario: Disable launch at login
- **WHEN** the user disables Launch at Login in settings or unchecks Start at Login in the menu bar status item
- **THEN** Nyvox unregisters itself from macOS login startup and reports the disabled state after the backend confirms it

#### Scenario: Autostart backend unavailable
- **WHEN** the launch-at-login backend fails or is unavailable
- **THEN** the UI leaves the previous effective state intact, reports a stable remediation message, and does not claim that launch-at-login is enabled

### Requirement: Startup window behavior
The system SHALL choose macOS startup visibility from onboarding and user context rather than always showing the settings window.

#### Scenario: First run or incomplete onboarding
- **WHEN** Nyvox starts and onboarding is incomplete
- **THEN** the settings window is shown so the user can complete setup

#### Scenario: Completed onboarding and background launch
- **WHEN** Nyvox starts from launch-at-login and onboarding is complete
- **THEN** Nyvox starts in the background with the menu bar status item available, hides its Dock icon, and does not interrupt the user with the settings window

#### Scenario: Direct user launch
- **WHEN** the user explicitly launches Nyvox from Finder, Dock, Spotlight, or another foreground launcher
- **THEN** Nyvox shows or restores the settings window unless it is already visible

### Requirement: Platform-specific desktop integration modules
The system SHALL keep desktop integration, permission routing, insertion recovery, and diagnostics behavior behind platform-specific modules.

#### Scenario: macOS integration surface
- **WHEN** macOS desktop integration behavior is needed
- **THEN** common code calls the macOS platform module for readiness, permissions, insertion recovery, insertion diagnostics, menu-bar-relevant labels, and platform capability values

#### Scenario: Windows integration surface
- **WHEN** Windows platform behavior is needed
- **THEN** common code calls the Windows platform module for readiness, permissions, native insertion diagnostics, and insertion recovery without reusing macOS-specific implementation branches

#### Scenario: Unsupported platform
- **WHEN** Nyvox runs on an unsupported desktop platform
- **THEN** the unsupported platform module returns stable unsupported states without sharing macOS or Windows partial implementations
