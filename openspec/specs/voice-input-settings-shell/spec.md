# voice-input-settings-shell Specification

## Purpose
Defines the settings shell information architecture, onboarding flow, validation behavior, and recognition setup surfaces.
## Requirements
### Requirement: Onboarding gates the settings shell
The settings window SHALL replace the regular sidebar/content layout with a dedicated onboarding flow until first-run onboarding is complete. The onboarding flow SHALL be presented as a visually unified, floating glass card with an interactive step-by-step progress tracker showing active, completed, and pending stages.

#### Scenario: Onboarding not yet complete
- **WHEN** the settings window is opened and `onboarding_complete` is false
- **THEN** the regular settings layout is hidden, and the onboarding wizard occupies the window as a floating glass card displaying the steps: Welcome/Disclosure → Recognition Setup → Permissions Grid → Hotkey Setup → Test Dictation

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
The settings shell and onboarding wizard SHALL let an ordinary user set up recognition by providing only an API key on the happy path, with advanced configurations (such as custom endpoints, experience path preferences, and recognition prompts) hidden by default under intuitive toggles to reduce visual noise. Entering the key SHALL reactively validate it and discover models via `GET /v1/models`, the model SHALL be chosen from a catalog-backed dropdown, the connection result SHALL be shown in plain language, and a custom endpoint SHALL be reachable via a lightweight toggle rather than buried. When more than one recognition path is proven, the shell SHALL expose an experience path preference; when the selected model is realtime-only, the shell SHALL expose a batch-fallback model choice.

#### Scenario: API key drives reactive validation and discovery
- **WHEN** the user enters or changes the API key
- **THEN** the system reactively validates it and runs `GET /v1/models` (one call covering auth, reachability, and discovery), surfacing a live status and a plain-language result without requiring a separate save-then-scan sequence

#### Scenario: OpenAI model chosen from a filtered dropdown
- **WHEN** discovery succeeds for the default OpenAI endpoint
- **THEN** the model is selected from a dropdown listing only catalog models present at the endpoint (unrelated models filtered out), each entry showing its speed and streaming tier, defaulting to the recommended model

#### Scenario: Plain-language connection result
- **WHEN** capability resolution completes
- **THEN** the result is presented as an experience (for example "已連線 · 穩定模式可用" or "金鑰無效") rather than a raw capability code

#### Scenario: Custom endpoint via a lightweight toggle
- **WHEN** the user switches the OpenAI / custom-endpoint toggle to custom
- **THEN** the endpoint URL and an optional API key become editable, the model is entered manually as free text (no discovery-driven dropdown), capability is still resolved automatically, and a known catalog model id served through the custom endpoint stays on the catalog fast path

#### Scenario: Path preference shown only when more than one path is proven
- **WHEN** the resolved profile proves both batch+SSE and realtime stream well
- **THEN** the shell offers an experience path preference whose options include only the proven paths and whose default is the robust path

#### Scenario: Fallback model shown for realtime-only models
- **WHEN** the selected model has no batch path
- **THEN** the shell exposes a batch-fallback model choice defaulting to a fast catalog model

#### Scenario: Saving an API key
- **WHEN** the user enters an API key
- **THEN** the key is written to the OS Keychain by the backend, the credential-present state becomes true, and the plaintext key is never returned to the frontend or shown in the UI

#### Scenario: API key field never prefilled
- **WHEN** the recognition setup is shown and a key is already stored
- **THEN** the API key input is empty with an indicator that a key is already saved, and typing a new value replaces the stored key while leaving it blank keeps the existing key

#### Scenario: Available in onboarding and settings
- **WHEN** the user is in the onboarding wizard recognition step or the Recognition settings section
- **THEN** the same reactive recognition setup is available so setup does not depend on environment variables

### Requirement: Settings window is not an insertion target
The settings window SHALL be excluded from voice input insertion targeting so that the existing self-window-focus rejection rule continues to hold under the new IA.

#### Scenario: Hotkey pressed while a settings input field is focused
- **WHEN** the hotkey is pressed while focus is inside any input/textarea/select of the settings window
- **THEN** the session either is rejected with the existing self-window-focus error or completes without inserting into the settings window's controls

#### Scenario: Onboarding wizard fields are also excluded
- **WHEN** the onboarding wizard exposes input fields (e.g., API key, endpoint URL)
- **THEN** those fields are treated as Nyvox-owned UI for the self-window-focus rule and are not used as voice insertion targets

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

### Requirement: Record-in-place hotkey setup
The settings shell SHALL present hotkey setup as a record-in-place field with a reduced, contextual control set and visible capture rules, in both settings and onboarding.

#### Scenario: Click field to record
- **WHEN** the user activates the activation-binding field
- **THEN** capture starts in place and the field indicates that it is recording, without requiring a separate dedicated "capture" button

#### Scenario: Live candidate preview in field
- **WHEN** capture is active
- **THEN** the field shows the in-progress chord live and, on completion, shows the captured candidate as pending until it is saved

#### Scenario: Contextual controls
- **WHEN** a captured candidate is pending
- **THEN** the shell offers save and discard for that candidate, and a reset-to-default control remains available, without exposing redundant controls when no candidate is pending

#### Scenario: Capture rules visible
- **WHEN** the user views the hotkey setup
- **THEN** the shell shows the rules for valid activation bindings (such as the modifier and reserved-key constraints) before the user attempts capture

#### Scenario: Onboarding uses the same record-in-place field
- **WHEN** the user reaches the onboarding hotkey step
- **THEN** the same record-in-place field, live preview, and capture rules are presented as in settings

#### Scenario: Record a bare right-side modifier on macOS
- **WHEN** a macOS user records a single right-side modifier (right Command, right Option, or right Control) in the binding field
- **THEN** the field captures it as that side-specific modifier and shows a side-specific label (e.g. 右 Command), while a multi-key chord normalizes its modifiers to the generic standard-shortcut form

### Requirement: macOS system integration settings
The settings shell SHALL expose macOS system integration controls for background presence and launch behavior without requiring developer mode.

#### Scenario: Show macOS background controls
- **WHEN** Nyvox runs on macOS and the user opens settings after onboarding
- **THEN** the settings UI exposes Launch at Login and background/menu-bar status controls in a user-facing section

#### Scenario: Toggle launch at login
- **WHEN** the user toggles Launch at Login
- **THEN** the setting is applied through the backend autostart mechanism, the UI reflects the confirmed backend state, and failures preserve the previous effective state

#### Scenario: Show listening pause state
- **WHEN** listening is paused or resumed from the menu bar
- **THEN** the settings UI shows the same listening state on the next read and does not display a stale active status

### Requirement: User-facing output behavior is AutoInsert-first
The settings shell SHALL present output behavior as AutoInsert-first with recovery fallback, not as a user-selectable output mode.

#### Scenario: Output section rendered
- **WHEN** the user opens Output settings
- **THEN** the UI explains that Nyvox attempts direct insertion first and preserves text for copy/retry fallback when insertion fails, without exposing an ordinary auto-insert versus clipboard-only toggle

#### Scenario: Clipboard fallback is recovery
- **WHEN** insertion cannot complete safely
- **THEN** the UI routes the user to the HUD recovery actions rather than asking the user to preselect clipboard-only behavior

### Requirement: Onboarding includes editable hotkey setup
The onboarding wizard SHALL let macOS users configure the activation hotkey instead of only displaying the default binding.

#### Scenario: Configure hotkey during onboarding
- **WHEN** the user reaches the onboarding hotkey step on macOS
- **THEN** the wizard provides capture, validation, save, and reset controls for ordinary supported activation chords

#### Scenario: Continue with default hotkey
- **WHEN** the user leaves the hotkey unchanged during onboarding
- **THEN** Nyvox keeps the default binding, clearly shows it, and uses it for the test dictation step

#### Scenario: Invalid onboarding hotkey
- **WHEN** the captured onboarding hotkey is invalid, reserved, or cannot be registered
- **THEN** Nyvox keeps the previous valid binding and shows a remediation message before the user proceeds

### Requirement: Language selection in settings
The settings shell SHALL expose a Language control that lists the supported locales and applies the selected locale, including Korean (`ko`) as a first-class selectable UI language.

#### Scenario: Choose a language
- **WHEN** the user opens General settings and selects a language from the Language control
- **THEN** the settings UI re-renders in that language, the choice is persisted, and the same language is used on the next launch

#### Scenario: Language control lists supported locales
- **WHEN** the user opens the Language control
- **THEN** it lists exactly the supported locales with their readable names, including Korean (`ko`) displayed as `한국어`, and indicates the active one

#### Scenario: Korean selected
- **WHEN** the user selects Korean from the Language control
- **THEN** settings, onboarding, HUD, diagnostics, and native labels use Korean where localized strings are available, with English fallback only for unexpected missing keys

### Requirement: Output script selection in settings
The settings shell SHALL expose an Output script control in the Output section with three options — Off, Traditional, and Simplified — each shown with a short description of its effect, and SHALL apply and persist the selection. The control's initial value SHALL be derived from the active UI locale (Traditional for zh-TW, Simplified for zh-CN, Off otherwise) until the user changes it.

#### Scenario: Choose output script
- **WHEN** the user opens Output settings and selects an output script option
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Output script options carry descriptions
- **WHEN** the user opens the Output script control
- **THEN** it lists Off, Traditional, and Simplified, each with a one-line description (for example, Traditional: convert Simplified characters to Traditional without changing your wording)

#### Scenario: Output script locale-derived default
- **WHEN** the Output script control has no saved value
- **THEN** it defaults from the resolved active locale (zh-TW → Traditional, zh-CN → Simplified, otherwise Off); a `system` locale is resolved to the OS locale first

### Requirement: Output text formatting controls in settings
The settings shell SHALL expose, in the Output section, a grouped set of Chinese text formatting controls — Auto spacing (on / off) and Punctuation width (leave-unchanged / full-width) — each shown with a short description of its effect, and SHALL apply and persist the selections. Initial values SHALL be derived from the active UI locale: Auto spacing on for zh-TW and zh-CN and off otherwise; Punctuation width leave-unchanged for all locales.

#### Scenario: Adjust a formatting control
- **WHEN** the user opens Output settings and changes Auto spacing or Punctuation width
- **THEN** the choice is persisted, applied to subsequent voice sessions, and retained on the next launch

#### Scenario: Formatting controls carry descriptions
- **WHEN** the user opens the formatting controls
- **THEN** each control lists its options with a one-line description of what it does

#### Scenario: Formatting locale-derived defaults
- **WHEN** the formatting controls have no saved values
- **THEN** Auto spacing defaults on for Chinese locales and off otherwise (a `system` locale resolved to the OS locale first), and Punctuation width defaults to leave-unchanged

### Requirement: Settings shell uses a top-tab information architecture
The system SHALL present the settings window with a responsive sidebar navigation layout on wider screen viewports (desktop/tablet), showing one selected section in a focused content area next to the sidebar at a time. On narrow screen viewports (mobile), the navigation SHALL collapse into a compact tab bar or slide-out menu. The navigation SHALL list the user-essential sections in order; the Diagnostics tab SHALL appear only when developer mode is enabled, positioned and visually marked as an advanced tab distinct from the everyday tabs.

#### Scenario: Settings window opened with onboarding complete
- **WHEN** the settings window is opened after onboarding is marked complete and developer mode is off
- **THEN** the window shows a vertical left sidebar listing the sections General, Recognition, Input, Output, Privacy, and About, and a content area next to it showing exactly one selected section at a time in a focused layout

#### Scenario: Active tab is clearly indicated
- **WHEN** a section is selected in the navigation sidebar
- **THEN** the active tab is visually distinguished from the other tabs (e.g., an active background highlight or sidebar indicator pill) so the user can tell which section is shown

#### Scenario: Diagnostics tab appears and is marked advanced under developer mode
- **WHEN** developer mode is enabled
- **THEN** the navigation additionally lists the Diagnostics tab, positioned after the everyday tabs and visually separated or marked as advanced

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
- **THEN** the navigation collapses into a compact tab bar or slide-out drawer, remaining fully functional without obscuring search or truncating labels, and the active section remains accessible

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

### Requirement: Premium visual styling and themes
The settings window and onboarding wizard SHALL utilize a cohesive glassmorphic theme featuring background blurs, micro-animations, drop shadows, and clean borders. Interactive elements SHALL display animated hover states and clearly visible focus rings that adapt gracefully to both light and dark system settings.

#### Scenario: Theme transition and responsive tokens
- **WHEN** the user switches between light and dark themes
- **THEN** all elements in the onboarding wizard and settings shell transition smoothly to colors and shadows mapped from the design tokens, maintaining legibility and AAA color contrast

#### Scenario: Reduced motion support
- **WHEN** the system prefers-reduced-motion setting is enabled
- **THEN** all non-essential visual transitions and layout animations are bypassed while keeping functional styling intact

### Requirement: Visual permissions grid dashboard
The system SHALL present system permissions (Microphone, Accessibility, Input Monitoring) in a visual grid dashboard format. Each permission SHALL be housed in a styled card containing a detailed rationale, descriptive status badge, and context-dependent action buttons.

#### Scenario: Render permission cards
- **WHEN** the permissions step of the onboarding wizard or the Privacy section is viewed
- **THEN** the UI displays separate cards for Microphone, Accessibility, and Input Monitoring, each showing a clear description of its purpose and its current live status badge (e.g. Allowed vs Action Required)

#### Scenario: Contextual permission action
- **WHEN** a permission is not yet granted
- **THEN** its card displays a prominent action button to trigger the system prompt or deep-link to the system settings pane; once granted, the button is replaced by a green checkmark or ready status label

