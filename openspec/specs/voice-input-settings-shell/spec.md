# voice-input-settings-shell Specification

## Purpose
TBD - created by archiving change rework-ui-floating-hud. Update Purpose after archive.
## Requirements
### Requirement: Settings shell uses a sidebar information architecture
The system SHALL present the settings window as a sidebar-driven application with one selected section visible in the content area at a time, instead of a single scrolling page that stacks every section.

#### Scenario: Settings window opened with onboarding complete
- **WHEN** the settings window is opened after onboarding is marked complete
- **THEN** the window shows a left-hand sidebar listing the sections General, Recognition, Input, Output, Privacy, Diagnostics, and About, and a right-hand content area showing exactly one selected section at a time

#### Scenario: Default selected section
- **WHEN** the settings window opens and no prior selection is recorded
- **THEN** the General section is selected by default

#### Scenario: Sidebar selection persists within a session
- **WHEN** the user clicks a different sidebar entry
- **THEN** the content area swaps to that section and the selection is retained while the window remains open

#### Scenario: Sections match the established settings IA
- **WHEN** the section contents are rendered
- **THEN** Recognition exposes endpoint base URL, credential source, model, language profile, partial transcript toggle, upload encoder, and provider capability; Input exposes hotkey, activation mode, microphone device (where available), and VAD/capture limits; Output exposes output mode and clipboard/insertion behavior notes; Privacy exposes remote-recognition disclosure state, endpoint host, raw-audio retention, and diagnostics policy; Diagnostics exposes permissions, provider, upload encoder, network, and last-session status; About exposes version and links

### Requirement: Onboarding gates the settings shell
The settings window SHALL replace the regular sidebar/content layout with a dedicated onboarding flow until first-run onboarding is complete.

#### Scenario: Onboarding not yet complete
- **WHEN** the settings window is opened and `onboarding_complete` is false
- **THEN** the regular sidebar/content layout is hidden, and an onboarding wizard occupies the window with the steps disclosure → recognition setup → permissions → hotkey → test dictation

#### Scenario: Onboarding wizard cannot be skipped silently
- **WHEN** the onboarding wizard is shown
- **THEN** the user cannot navigate to the regular settings sections without either completing the wizard or explicitly dismissing it via a clearly labelled "Set up later" action that records the decision in settings

#### Scenario: Onboarding completion unlocks the shell
- **WHEN** the user finishes the onboarding wizard (including the disclosure acknowledgement and a test dictation)
- **THEN** `onboarding_complete` is set to true, the wizard is dismissed, and subsequent openings of the settings window show the sidebar layout

### Requirement: Settings shell contains no mock or preview surfaces
The settings window SHALL NOT contain controls, panels, or text that simulate runtime behavior outside of an actual voice session or live diagnostics read.

#### Scenario: HUD preview buttons removed
- **WHEN** the settings window is rendered in any section
- **THEN** it MUST NOT contain "Preview recording", "Preview partials", "Preview rate limit", "Preview recovery", or any other button that synthesizes a HUD state without an underlying session

#### Scenario: Mock session events removed
- **WHEN** the settings window loads
- **THEN** it MUST NOT call a Tauri command whose sole purpose is to return hard-coded/sample session events for display

#### Scenario: Diagnostics show live or "none" only
- **WHEN** the Diagnostics section is shown and no real session has occurred yet
- **THEN** it shows an explicit "no session yet" state and does not display fabricated transcript text, audio levels, or timing values

#### Scenario: Hard-coded sample transcript strings removed
- **WHEN** the settings window or its embedded components are rendered
- **THEN** they MUST NOT display Chinese or English placeholder transcript sentences (e.g., "辨識中的 partial transcript 會顯示在這裡", "正在辨識 partial transcript", "保存的辨識文字 / preserved transcript") as if they were live data

### Requirement: Settings window lifecycle is independent of background hotkey listener
Closing the settings window SHALL NOT terminate the background voice input listener or remove the HUD window's ability to appear on the next hotkey activation.

#### Scenario: Settings window closed via window controls
- **WHEN** the user closes the settings window using its native window controls
- **THEN** the Nyvox process keeps running in the background, the global hotkey listener stays registered, and pressing the hotkey still starts a session and shows the HUD

#### Scenario: Reopening settings does not reset state
- **WHEN** the user later reopens the settings window (via a menu bar item, tray icon, or relaunch)
- **THEN** the settings window shows the current persisted settings and the most recent real diagnostics snapshot, not a fresh "demo" state

#### Scenario: Quit is a distinct action
- **WHEN** the user explicitly chooses Quit (from the app menu or a Quit action exposed by the background presence)
- **THEN** the background listener stops, the HUD window is hidden/destroyed, and the process exits — this is the only way to terminate the background listener from the UI

### Requirement: User-editable recognition setup
The settings shell and onboarding wizard SHALL let an ordinary user configure the OpenAI-compatible recognition endpoint, model, and API key from the UI, without requiring environment variables or manual Keychain edits.

#### Scenario: Editing endpoint and model
- **WHEN** the user edits the endpoint base URL and model in the Recognition setup form and saves
- **THEN** the values are persisted to the settings store and reflected on the next settings/diagnostics read, and empty endpoint or model values are rejected with a visible error

#### Scenario: Saving an API key
- **WHEN** the user enters an API key in the recognition setup form and saves
- **THEN** the key is written to the OS Keychain by the backend, the diagnostics credential-present state becomes true, and the plaintext key is never returned to the frontend or shown in the UI

#### Scenario: API key field never prefilled
- **WHEN** the recognition setup form is shown and a key is already stored
- **THEN** the API key input is empty with an indicator that a key is already saved, and typing a new value replaces the stored key while leaving it blank keeps the existing key

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the same editable endpoint/model/API-key form is available so setup does not depend on environment variables

### Requirement: Settings window is not an insertion target
The settings window SHALL be excluded from voice input insertion targeting so that the existing self-window-focus rejection rule continues to hold under the new IA.

#### Scenario: Hotkey pressed while a settings input field is focused
- **WHEN** the hotkey is pressed while focus is inside any input/textarea/select of the settings window
- **THEN** the session either is rejected with the existing self-window-focus error or completes without inserting into the settings window's controls

#### Scenario: Onboarding wizard fields are also excluded
- **WHEN** the onboarding wizard exposes input fields (e.g., API key, endpoint URL)
- **THEN** those fields are treated as Nyvox-owned UI for the self-window-focus rule and are not used as voice insertion targets

