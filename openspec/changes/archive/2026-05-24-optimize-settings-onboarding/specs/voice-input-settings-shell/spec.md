## ADDED Requirements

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


## MODIFIED Requirements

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
