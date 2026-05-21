## RENAMED Requirements

- FROM: `### Requirement: Settings shell uses a sidebar information architecture`
- TO: `### Requirement: Settings shell uses a top-tab information architecture`

## MODIFIED Requirements

### Requirement: Settings shell uses a top-tab information architecture
The system SHALL present the settings window with a horizontal tab bar at the top of the window, showing one selected section in a single-column, focused content area below it at a time, instead of a single scrolling page that stacks every section or a left-hand sidebar. The tab bar SHALL list the user-essential sections in order; the Diagnostics tab SHALL appear only when developer mode is enabled, positioned and visually marked as an advanced tab distinct from the everyday tabs.

#### Scenario: Settings window opened with onboarding complete
- **WHEN** the settings window is opened after onboarding is marked complete and developer mode is off
- **THEN** the window shows a top tab bar listing the sections General, Recognition, Input, Output, Privacy, and About, and a content area below showing exactly one selected section at a time in a single-column focused layout

#### Scenario: Active tab is clearly indicated
- **WHEN** a section is selected in the tab bar
- **THEN** the active tab is visually distinguished from the other tabs (e.g., an active underline/indicator) so the user can tell which section is shown

#### Scenario: Diagnostics tab appears and is marked advanced under developer mode
- **WHEN** developer mode is enabled
- **THEN** the tab bar additionally lists the Diagnostics tab, positioned after the everyday tabs and visually separated or marked as advanced

#### Scenario: Default selected section
- **WHEN** the settings window opens and no prior selection is recorded
- **THEN** the General section is selected by default

#### Scenario: Tab selection persists within a session
- **WHEN** the user activates a different tab
- **THEN** the content area swaps to that section and the selection is retained while the window remains open

#### Scenario: Sections match the slimmed settings IA
- **WHEN** the section contents are rendered with developer mode off
- **THEN** Recognition exposes endpoint base URL, model, API key, a recognition Prompts field, and the capability-scan action; Input exposes hotkey and an editable activation mode; Output exposes the AutoInsert-first behavior with its recovery-fallback explanation and the output script/spacing/punctuation controls (and NOT a user-selectable insert-vs-clipboard output mode); Privacy exposes remote-recognition disclosure state, endpoint host, raw-audio retention, and diagnostics policy; About exposes version, platform, and the developer-mode toggle — and implementation-detail fields (credential source, upload encoder, realtime endpoint/model, provider capability, fixed capture limits, insertion internals) are NOT shown outside developer mode

#### Scenario: Tab bar stays usable in a narrow window
- **WHEN** the settings window is made narrow enough that the tabs cannot all fit on one line
- **THEN** the tab bar remains usable without obscuring the search affordance and without truncating tab labels to an unreadable state (e.g., it wraps or scrolls horizontally), and the selected tab stays reachable

## ADDED Requirements

### Requirement: Settings search and quick jump
The settings shell SHALL provide a search affordance that lets the user find and jump to a specific setting by typing keywords, without manually scanning each section.

#### Scenario: Filtering settings by keyword
- **WHEN** the user types a keyword into the settings search field
- **THEN** the shell surfaces matching settings (by their visible labels) and lets the user select a match

#### Scenario: Selecting a search match navigates to the setting
- **WHEN** the user selects a search match
- **THEN** the shell switches to the tab that contains that setting and brings the matched setting into view

#### Scenario: Search respects developer-mode gating
- **WHEN** developer mode is off and the user searches
- **THEN** settings that only exist under developer mode are not offered as matches and their labels are not revealed

#### Scenario: Search labels stay consistent with the UI
- **WHEN** the search index is built
- **THEN** each searchable setting's label and target are derived from the same localized source used to render that setting, so search terms and navigation targets do not drift from the visible labels

### Requirement: Keyboard navigation and visible focus
The settings shell SHALL be operable by keyboard with standard tab semantics and SHALL render a clearly visible focus indicator on the focused control, so the UI is usable without a pointer.

#### Scenario: Tab bar exposes tab semantics
- **WHEN** the top tab bar is rendered
- **THEN** it uses `role="tablist"` with each tab as `role="tab"` and the content area as a `role="tabpanel"` associated to its tab (e.g., via `aria-labelledby`), and the active tab carries `aria-selected`

#### Scenario: Navigating tabs by keyboard
- **WHEN** the user moves focus across the tab bar using the arrow keys and activates a tab with Enter or Space
- **THEN** the corresponding section is selected and marked as the active tab

#### Scenario: Visible focus on interactive controls
- **WHEN** any interactive control (tab, button, toggle, input, select, search field) receives keyboard focus
- **THEN** a visible focus indicator is shown on that control using the active theme's focus styling

### Requirement: Appearance theme control in settings
The settings shell SHALL expose a control that lets the user choose the appearance theme (system, light, or dark), wiring the UI to the appearance-theme capability.

#### Scenario: Theme control present in settings
- **WHEN** the settings window is shown after onboarding is complete
- **THEN** a control is available that lets the user select system, light, or dark appearance, and the current selection is indicated

#### Scenario: Changing theme from settings takes effect immediately
- **WHEN** the user changes the theme via the settings control
- **THEN** the settings window re-themes immediately and the choice is persisted
