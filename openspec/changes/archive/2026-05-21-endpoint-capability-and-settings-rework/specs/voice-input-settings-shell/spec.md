## MODIFIED Requirements

### Requirement: Settings shell uses a sidebar information architecture
The system SHALL present the settings window as a sidebar-driven application with one selected section visible in the content area at a time, instead of a single scrolling page that stacks every section. The default (non-developer) sidebar SHALL list only the user-essential sections; the Diagnostics section SHALL appear only when developer mode is enabled.

#### Scenario: Settings window opened with onboarding complete
- **WHEN** the settings window is opened after onboarding is marked complete and developer mode is off
- **THEN** the window shows a left-hand sidebar listing the sections General, Recognition, Input, Output, Privacy, and About, and a right-hand content area showing exactly one selected section at a time

#### Scenario: Diagnostics section appears under developer mode
- **WHEN** developer mode is enabled
- **THEN** the sidebar additionally lists the Diagnostics section

#### Scenario: Default selected section
- **WHEN** the settings window opens and no prior selection is recorded
- **THEN** the General section is selected by default

#### Scenario: Sidebar selection persists within a session
- **WHEN** the user clicks a different sidebar entry
- **THEN** the content area swaps to that section and the selection is retained while the window remains open

#### Scenario: Sections match the slimmed settings IA
- **WHEN** the section contents are rendered with developer mode off
- **THEN** Recognition exposes endpoint base URL, model, API key, a recognition Prompts field, and the capability-scan action; Input exposes hotkey and an editable activation mode; Output exposes output mode; Privacy exposes remote-recognition disclosure state, endpoint host, raw-audio retention, and diagnostics policy; About exposes version, platform, and the developer-mode toggle — and implementation-detail fields (credential source, upload encoder, realtime endpoint/model, provider capability, fixed capture limits, insertion internals) are NOT shown outside developer mode

## ADDED Requirements

### Requirement: Developer mode reveals advanced surfaces in settings
The settings shell SHALL provide a developer-mode toggle (off by default) that reveals the Diagnostics section and advanced/implementation-detail fields, and SHALL hide them when off.

#### Scenario: Toggling developer mode
- **WHEN** the user enables the developer-mode toggle in settings
- **THEN** the Diagnostics section becomes available and advanced fields appear in the relevant sections, and disabling it hides them again

#### Scenario: Default state is non-developer
- **WHEN** a user opens settings without ever enabling developer mode
- **THEN** no Diagnostics section and no advanced/implementation-detail fields are shown

### Requirement: User-editable activation mode and recognition prompt
The settings shell and onboarding wizard SHALL let an ordinary user change the activation mode and the recognition prompt from the UI, and these SHALL be real persisted controls rather than read-only displays.

#### Scenario: Editing activation mode
- **WHEN** the user changes the activation mode control between push-to-talk and toggle and the change is applied
- **THEN** the value is persisted and reflected on the next settings read, and subsequent sessions use the chosen activation behavior

#### Scenario: Editing the recognition prompt
- **WHEN** the user edits the recognition Prompts field
- **THEN** the value is persisted and used as the provider recognition prompt for subsequent sessions

#### Scenario: Prompt placeholder seeds a language hint
- **WHEN** the recognition Prompts field is empty
- **THEN** its placeholder shows a default language hint as guidance, but an empty field sends no prompt to the provider
