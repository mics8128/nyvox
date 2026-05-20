# voice-input-ui Specification

## Purpose
TBD - created by archiving change build-efficient-voice-input. Update Purpose after archive.
## Requirements
### Requirement: Voice input HUD lifecycle
The system SHALL provide a lightweight HUD/pill as the primary user interface during active voice input sessions.

#### Scenario: Recording begins
- **WHEN** a voice session enters the recording state
- **THEN** the HUD becomes visible and shows recording status, live audio level or waveform feedback, elapsed recording time, sanitized endpoint host, and a cancel affordance

#### Scenario: Recognition begins
- **WHEN** a voice session enters the recognizing state
- **THEN** the HUD shows a recognizing/loading state and the sanitized endpoint host being used for recognition

#### Scenario: Partial transcript available
- **WHEN** streaming partial transcript text is emitted during recognition
- **THEN** the HUD displays the stable partial transcript without exposing raw diagnostic metadata or API secrets

#### Scenario: Batch-only recognition
- **WHEN** partial transcript display is disabled or the provider is classified as batch-only
- **THEN** the HUD shows a waiting/transcribing state without implying that live partial text is available

#### Scenario: Insertion begins
- **WHEN** final text is ready and the session enters the inserting state
- **THEN** the HUD shows that text is being inserted into the active or captured target, including target application name when safely available

#### Scenario: Session succeeds
- **WHEN** text insertion or clipboard output succeeds
- **THEN** the HUD shows a short success toast indicating whether text was inserted or copied and then returns to idle/hidden state

#### Scenario: Session cancelled
- **WHEN** the user cancels an active voice session from the HUD or hotkey flow
- **THEN** the HUD shows a cancelled state briefly and no transcript is inserted

### Requirement: HUD failure recovery
The system SHALL use the HUD to recover from insertion, target, network, and recognition failures without silently losing final or partial text.

#### Scenario: Final text exists but insertion fails
- **WHEN** final text exists and insertion fails
- **THEN** the HUD displays a recovery card containing the final text, stable error category, and actions to copy, retry insertion, and close

#### Scenario: Target changes before insertion
- **WHEN** the insertion target changes or becomes unavailable before automatic insertion
- **THEN** the HUD prevents silent insertion into an unexpected target and offers copy and retry actions using the preserved final text

#### Scenario: Partial text exists but recognition fails
- **WHEN** streaming recognition fails after partial text has been displayed
- **THEN** the HUD preserves the partial text for user visibility and reports a stable recognition error without presenting the partial as successfully inserted text

#### Scenario: No useful transcript produced
- **WHEN** recognition or post-processing produces empty final text
- **THEN** the HUD shows a non-error empty-input outcome and does not offer insertion retry

### Requirement: First-run onboarding
The system SHALL guide new users through first-run onboarding before allowing production voice recognition sessions, using highly concise copy and only displaying necessary instructions to minimize user friction.

#### Scenario: Remote recognition disclosure not acknowledged
- **WHEN** the user has not acknowledged the remote-recognition disclosure
- **THEN** onboarding explains that MVP audio is sent to the configured OpenAI-compatible endpoint, shows the sanitized endpoint host when available, states that API keys are stored in Keychain, and states that raw audio is not saved by default

#### Scenario: Endpoint and credential setup
- **WHEN** onboarding reaches recognition setup
- **THEN** the user can configure endpoint base URL, API key, model, and language profile, and can run a capability test before continuing

#### Scenario: Required permissions missing
- **WHEN** microphone, Accessibility, or Input Monitoring permissions are missing during onboarding on macOS
- **THEN** onboarding shows the missing permission, why it is needed, and a remediation action that opens or points to the relevant System Settings pane

#### Scenario: Hotkey setup
- **WHEN** onboarding reaches input setup
- **THEN** the user can configure or accept a default hotkey and choose the MVP activation behavior supported by the current build

#### Scenario: Test dictation
- **WHEN** onboarding setup is complete
- **THEN** the user can run a test dictation that exercises the HUD, capture, recognition, post-processing, and selected output mode before onboarding is marked complete

### Requirement: Settings information architecture
The system SHALL organize the MVP settings UI into clear, clutter-free sections that match the voice input workflow, utilizing concise descriptions and eliminating wordy or redundant explanations.

#### Scenario: Settings opened
- **WHEN** the user opens settings
- **THEN** the UI exposes sections for General status, Recognition, Input, Output, Privacy, Diagnostics, and Advanced/Future features

#### Scenario: Recognition settings shown
- **WHEN** the Recognition section is shown
- **THEN** it includes endpoint base URL, credential source, model, language profile, partial transcript toggle, upload encoder, and provider capability classification

#### Scenario: Input settings shown
- **WHEN** the Input section is shown
- **THEN** it includes hotkey behavior, microphone device where available, capture limits, and VAD/silence settings exposed by the MVP

#### Scenario: Output settings shown
- **WHEN** the Output section is shown
- **THEN** it includes output mode, insertion behavior, target-change behavior, clipboard fallback behavior, and any platform-specific safety notes

#### Scenario: Privacy settings shown
- **WHEN** the Privacy section is shown
- **THEN** it displays the current remote-recognition disclosure state, endpoint host, raw-audio retention status, and diagnostics data policy

### Requirement: MVP output mode UI
The system SHALL expose MVP output modes that let users choose between automatic insertion and clipboard-only output, while reserving preview-first for a later milestone.

#### Scenario: Auto-insert mode selected
- **WHEN** output mode is set to auto-insert
- **THEN** completed sessions attempt insertion through the platform adapter and fall back to HUD recovery when insertion is unsafe or fails

#### Scenario: Clipboard-only mode selected
- **WHEN** output mode is set to clipboard-only
- **THEN** completed sessions copy final text to the clipboard, show a copied HUD toast, and do not attempt platform text insertion

#### Scenario: Preview-first reserved
- **WHEN** the UI references preview-first behavior in the MVP
- **THEN** it is clearly marked as future/disabled or hidden, and the system does not imply that a full preview editor is implemented

### Requirement: Basic diagnostics UI
The system SHALL present basic diagnostics in a user-readable layout separate from advanced debug details.

#### Scenario: Diagnostics opened
- **WHEN** the user opens diagnostics
- **THEN** the UI shows cards for permissions, recognition provider, upload encoder, network reachability, and last session performance

#### Scenario: Last session shown
- **WHEN** a completed or failed session exists
- **THEN** diagnostics show privacy-preserving stage timings and final status without raw audio, API keys, or target application text body

#### Scenario: Advanced diagnostics reserved
- **WHEN** advanced diagnostics are referenced in the MVP
- **THEN** they are presented as an expandable/future area or developer-only surface and do not require storing raw audio by default

### Requirement: Deferred advanced UI boundaries
The system SHALL explicitly separate MVP UI features from future advanced features so users are not misled about implemented behavior.

#### Scenario: Debug retention referenced
- **WHEN** debug audio retention is referenced in the MVP UI or documentation
- **THEN** it is described as off by default and future/disabled unless an explicit implementation and disclosure are present

#### Scenario: Vocabulary manager referenced
- **WHEN** vocabulary management is referenced in the MVP UI or documentation
- **THEN** the UI may expose only the MVP vocabulary hook/status, while full alias management is marked as a future vocabulary manager

#### Scenario: Advanced diagnostics referenced
- **WHEN** advanced diagnostics are referenced in the MVP UI or documentation
- **THEN** the UI distinguishes basic diagnostics available now from deeper developer diagnostics planned for later

