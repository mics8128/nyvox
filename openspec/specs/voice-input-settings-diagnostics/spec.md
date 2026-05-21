# voice-input-settings-diagnostics Specification

## Purpose
Defines persisted voice input settings, diagnostics state, developer-only diagnostics, and privacy disclosure behavior.
## Requirements
### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, capture limits, output mode, an output script normalization preference (Off, Traditional, or Simplified) defaulted from the active locale, Chinese text formatting preferences (auto spacing and punctuation width) defaulted from the active locale, developer mode, the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a recognition language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint. The output script and Chinese text formatting preferences are output-only normalizations and are distinct from any recognition language profile.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Older settings file without new fields
- **WHEN** a settings file predating recent changes is loaded (no path preference, fallback model, realtime session shape, or full profile)
- **THEN** the system parses it with safe defaults, treats the endpoint profile as stale, and re-resolves capability on the next connection without manual user action

#### Scenario: Path preference configured
- **WHEN** the user selects an experience path preference and more than one path is proven
- **THEN** the system persists the choice and subsequent sessions use that path; when only one path is proven the preference has no effect

#### Scenario: Fallback model configured for realtime-only primary
- **WHEN** the primary model has no batch path and the user sets a batch-fallback model
- **THEN** the system persists it and uses it for batch recovery from realtime failures

#### Scenario: Recognition prompt defaults to a Traditional-Chinese hint
- **WHEN** recognition setup is first shown with no saved prompt
- **THEN** the recognition prompt is seeded with a Traditional-Chinese hint (clearable); an empty prompt sends no prompt to the provider

#### Scenario: Recognition model configured
- **WHEN** the user selects a primary recognition model
- **THEN** capability is resolved for that model (catalog lookup or behavioral probe) and the persisted profile records which paths and realtime session shape support it

#### Scenario: Output mode configured
- **WHEN** the user selects auto-insert or clipboard-only output mode
- **THEN** subsequent sessions apply that output mode after post-processing final text

#### Scenario: Output script configured
- **WHEN** the user selects an output script of Off, Traditional, or Simplified
- **THEN** the system persists it and applies it during post-processing of partial and final text for subsequent sessions

#### Scenario: Chinese text formatting configured
- **WHEN** the user changes auto spacing or punctuation width
- **THEN** the system persists each preference and applies them during post-processing for subsequent sessions

#### Scenario: Older settings file without output script or formatting fields
- **WHEN** a settings file predating these changes is loaded with no output script or text formatting fields
- **THEN** the system derives them from the resolved active locale (a `system` locale resolved to the OS locale first; output script and auto spacing follow zh-TW → Traditional/on, zh-CN → Simplified/on, otherwise Off/off; punctuation width leave-unchanged) without manual user action

### Requirement: API key storage
The system SHALL store API keys through the OS-backed platform credential integration in release builds and SHALL never persist keys to plain configuration files.

#### Scenario: macOS Keychain available
- **WHEN** the user saves an API key on macOS and the system keychain is reachable
- **THEN** the key is written to the keychain under a Nyvox-scoped service identifier and excluded from any exported config or diagnostics file

#### Scenario: Windows credential store available
- **WHEN** the user saves an API key on Windows and the OS-backed credential store is reachable
- **THEN** the key is written through the platform credential integration under a Nyvox-scoped service identifier and excluded from any exported config or diagnostics file

#### Scenario: Platform credential store unavailable
- **WHEN** the release platform credential store is not reachable
- **THEN** the system refuses to persist the API key, surfaces a stable storage error, and prompts the user to resolve the credential storage issue

#### Scenario: Development credential source
- **WHEN** an explicit development credential source provides an API key at startup or in a debug build
- **THEN** the system uses that key for the session and displays a credential-source indicator in the UI without writing the key to plain release settings

### Requirement: Permission diagnostics
The system SHALL report the actual platform readiness state for microphone access, hotkey delivery, and text insertion readiness (re-queried from the platform, never a hardcoded ready state), and SHALL provide an in-application flow to grant or remediate each missing capability.

#### Scenario: macOS permission healthy
- **WHEN** microphone, Accessibility, and Input Monitoring permissions are available on macOS
- **THEN** diagnostics report the voice input system as ready

#### Scenario: macOS permission blocked
- **WHEN** any required macOS permission is missing or blocked by the operating system
- **THEN** diagnostics report the specific blocked permission by re-querying the platform and provide a remediation pointer to the relevant System Settings pane

#### Scenario: User requests a missing permission
- **WHEN** the user invokes the grant action for a missing permission
- **THEN** the system triggers the operating-system permission prompt for that permission (registering the application into the relevant Accessibility or Input Monitoring list where applicable) and opens the corresponding System Settings privacy pane

#### Scenario: Permission granted while the prompt is shown
- **WHEN** a permission is missing and the permission surface is visible
- **THEN** the system periodically re-checks permission state and reflects a newly granted permission without requiring a manual reload

#### Scenario: Accessibility granted but not yet effective
- **WHEN** Accessibility has been granted but text insertion (event posting) is still not effective for the running process
- **THEN** the system detects this stale state and offers the user a relaunch action so the grant takes effect

#### Scenario: Windows readiness healthy
- **WHEN** microphone access, input device availability, hotkey registration, and insertion support are available on Windows
- **THEN** diagnostics report the voice input system as ready

#### Scenario: Windows readiness blocked
- **WHEN** microphone access, input device availability, hotkey registration, or insertion support is blocked on Windows
- **THEN** diagnostics report the specific blocked capability and provide Windows-appropriate remediation guidance without showing macOS System Settings links

### Requirement: Endpoint and model diagnostics
The system SHALL expose recognition backend status, including configured endpoint host, primary model, batch-fallback model when applicable, credential presence, the resolved endpoint profile (supported paths, realtime session shape, batch-fallback availability), selected upload encoder, and provider compatibility.

#### Scenario: Endpoint ready
- **WHEN** the endpoint base URL, API key, and model are configured and a fresh profile exists
- **THEN** diagnostics report the recognition backend as ready and include the supported paths, the realtime session shape, and the selected path preference in effect

#### Scenario: Credential missing
- **WHEN** the selected backend requires an API key but no usable credential is available
- **THEN** diagnostics report a credential configuration error and prevent recognition startup

#### Scenario: Realtime-only model without fallback
- **WHEN** the primary model is realtime-only and no batch-fallback model is configured
- **THEN** diagnostics surface that a dropped realtime session cannot recover and prompt the user to choose a fallback model

#### Scenario: Profile stale
- **WHEN** the endpoint or model has changed since the profile was measured
- **THEN** diagnostics report the profile as stale and that capability will be re-resolved on the next connection

### Requirement: Network reachability diagnostics
The system SHALL detect and report when the configured recognition endpoint is not reachable.

#### Scenario: Endpoint unreachable
- **WHEN** the system cannot reach the configured endpoint host
- **THEN** diagnostics report a network reachability error with the sanitized host, retry suggestion, and last known reachable timestamp

#### Scenario: Reachability recovers
- **WHEN** a previously unreachable endpoint becomes reachable again
- **THEN** diagnostics clear the reachability error on the next successful probe or session

### Requirement: Privacy-preserving performance diagnostics
The system SHALL collect performance diagnostics for capture, upload encoding, recognition, post-processing, and insertion without storing raw audio by default.

#### Scenario: Session completes
- **WHEN** a voice input session completes
- **THEN** diagnostics include stage timings, upload encoder name, encoded payload size, first-delta latency when streaming was used, selected backend, sanitized endpoint host, selected model, and final status

#### Scenario: Debug audio disabled
- **WHEN** diagnostics are collected under default settings
- **THEN** raw audio content and target application text content are not persisted

### Requirement: Remote-recognition user disclosure
The system SHALL clearly disclose in the user interface that audio is sent to a remote OpenAI-compatible endpoint for recognition in the MVP.

#### Scenario: First-run disclosure
- **WHEN** the user opens Nyvox for the first time or has not yet acknowledged remote recognition disclosure
- **THEN** the UI presents a disclosure describing what data leaves the device, the configured endpoint host, and a link to privacy details before allowing recognition to start

#### Scenario: Endpoint host displayed during sessions
- **WHEN** a voice session is active or settings are open
- **THEN** the UI displays the sanitized endpoint host so the user can verify where audio is being sent

### Requirement: Re-open onboarding from settings
The system SHALL let the user re-open the first-run onboarding wizard after it has been completed, without clearing existing settings or credentials.

#### Scenario: User re-opens onboarding
- **WHEN** the user invokes the re-open onboarding action from settings
- **THEN** the system resets only the onboarding completion state and presents the onboarding wizard again

#### Scenario: Settings preserved across re-onboarding
- **WHEN** onboarding is re-opened
- **THEN** the configured endpoint, model, API key, and hotkey remain unchanged

### Requirement: Saved-configuration streaming API test
The settings diagnostics UI SHALL expose an explicit test action that validates real streaming recognition using the saved Nyvox recognition settings and stored API key.

#### Scenario: Streaming test action shown
- **WHEN** diagnostics or recognition setup is shown and a saved endpoint/model exists
- **THEN** the UI offers a clearly labeled live streaming API test that states it will contact the configured provider using the stored credential

#### Scenario: Streaming test succeeds
- **WHEN** the user runs the live streaming API test and the provider returns valid streaming events and a completed result
- **THEN** diagnostics show realtime streaming as verified for the saved configuration when realtime audio append/commit and committed-item correlation succeed, including sanitized endpoint host, realtime endpoint host, model, realtime model mapping, event counts, and timing summary

#### Scenario: Streaming test fails
- **WHEN** the live streaming API test fails because of missing credentials, network failure, authentication, timeout, provider incompatibility, or batch-only behavior
- **THEN** diagnostics show a stable failure category and remediation hint without exposing the API key, raw audio, or transcript body

#### Scenario: Provider supports only batch SSE
- **WHEN** the saved configuration supports multipart SSE but not realtime audio append and commit
- **THEN** diagnostics classify it as `batch+sse` and explain that optimized realtime voice input is unavailable until a realtime-capable model/provider is configured

#### Scenario: Default diagnostics refresh
- **WHEN** the diagnostics panel refreshes automatically or the app starts normally
- **THEN** it MUST NOT run the live streaming API test unless the user explicitly starts it

### Requirement: Developer mode gates advanced diagnostics
The system SHALL provide a developer-mode setting, off by default, that gates advanced diagnostics and implementation-detail fields. With developer mode off, the user-facing UI SHALL show only the essential surfaces; with it on, the Diagnostics section and advanced fields SHALL be revealed. Any diagnostic field that is shown SHALL reflect a real persisted or measured value, never a hardcoded placeholder.

#### Scenario: Developer mode off (default)
- **WHEN** developer mode is off
- **THEN** the Diagnostics section is hidden and advanced fields (credential source, upload encoder, realtime endpoint and model, network internals, capability-scan detail, realtime smoke test, last-session detail) are not shown

#### Scenario: Developer mode on
- **WHEN** the user enables developer mode
- **THEN** the Diagnostics section and the advanced fields become visible

#### Scenario: Advanced diagnostics are real, not placeholders
- **WHEN** advanced diagnostics are shown
- **THEN** the provider capability reflects the persisted scan result, and any value that cannot be measured or persisted is omitted rather than displayed as a fixed placeholder

### Requirement: Hotkey binding settings
The settings UI SHALL expose the current activation binding, activation mode, backend selection, and validation status.

#### Scenario: Show active binding
- **WHEN** the user opens input settings
- **THEN** the UI shows the active binding label, activation mode, and the backend currently responsible for delivery

#### Scenario: Save captured binding
- **WHEN** the user confirms a captured binding
- **THEN** the system persists the normalized binding and applies it to subsequent voice sessions

#### Scenario: Candidate is read-only
- **WHEN** the user is choosing a hotkey in settings
- **THEN** the UI records a candidate through capture and does not expose a free-text hotkey entry field

#### Scenario: Invalid binding is rejected
- **WHEN** the user enters or captures a binding that cannot be parsed, normalized, or registered
- **THEN** the UI rejects the change, keeps the previous working binding, and shows a remediation message

### Requirement: Hotkey diagnostics
The diagnostics UI SHALL report hotkey backend readiness without exposing arbitrary key history.

#### Scenario: Hotkey backend healthy
- **WHEN** the configured activation binding is registered and ready
- **THEN** diagnostics report the backend kind, normalized binding label, and healthy status

#### Scenario: Hotkey backend fallback
- **WHEN** the preferred backend cannot register the configured binding but a safe fallback binding is active
- **THEN** diagnostics report both the failed binding and the active fallback without claiming the original binding is working

#### Scenario: Hotkey capture privacy
- **WHEN** the user is not actively recording a binding in settings
- **THEN** diagnostics do not store or display recent arbitrary keystrokes

### Requirement: macOS system integration diagnostics
The diagnostics surface SHALL report macOS background and launch-at-login state without exposing sensitive data.

#### Scenario: Menu bar state reported
- **WHEN** diagnostics are loaded on macOS
- **THEN** they report whether the menu bar status item is available and whether listening is active or paused

#### Scenario: Launch at login state reported
- **WHEN** diagnostics are loaded on macOS
- **THEN** they report the confirmed backend launch-at-login state and any stable remediation code if the backend is unavailable

### Requirement: macOS insertion diagnostics are user-comprehensible
The diagnostics surface SHALL distinguish macOS direct insertion from clipboard-mediated recovery in plain language.

#### Scenario: Direct insertion shown
- **WHEN** the most recent macOS insertion attempt used direct Unicode event insertion
- **THEN** diagnostics identify it as direct AutoInsert and do not imply that Nyvox used the clipboard

#### Scenario: Recovery fallback shown
- **WHEN** the most recent macOS insertion recovery used copy or pasteboard retry
- **THEN** diagnostics identify it as explicit recovery fallback and show clipboard save/restore counters when available

#### Scenario: No transcript payloads
- **WHEN** insertion diagnostics are exported or displayed
- **THEN** they include path, elapsed time, status, and stable error categories, but not transcript text, target application content, or clipboard payloads

### Requirement: Developer-only local session diagnostics
The system SHALL provide a bounded local diagnostics timeline for recent voice-session metadata only when developer mode is enabled. The timeline SHALL be in-memory by default, SHALL NOT be uploaded automatically, and SHALL NOT store raw audio, API keys, full endpoint URLs, or target application text. When developer mode is enabled, the timeline MAY include the recognized/post-processed transcript text of session events for debugging; this transcript text SHALL exist only in the in-memory developer timeline, SHALL be cleared when developer mode is disabled, and SHALL NEVER be persisted to disk or uploaded. Diagnostics outside this developer timeline SHALL continue to record only whether text was present, never the transcript body.

#### Scenario: Developer mode records session metadata
- **WHEN** developer mode is enabled and a non-audio-level session event is dispatched
- **THEN** diagnostics record event kind, HUD state, sequence, text presence, sanitized endpoint host when available, stable error/message codes, dropped audio-level event count, and — only in this in-memory developer timeline — the recognized/post-processed transcript text

#### Scenario: Developer mode disabled
- **WHEN** developer mode is disabled
- **THEN** the local diagnostics timeline (including any transcript text) is cleared, no new session metadata is collected, and the Diagnostics UI does not expose the timeline

#### Scenario: Transcript text stays in the developer timeline only
- **WHEN** a session event includes transcript text
- **THEN** the transcript text appears only in the in-memory developer timeline, is never persisted to disk or uploaded, and diagnostics outside the developer timeline record only whether text was present, never the transcript body

#### Scenario: Privacy-sensitive fields omitted everywhere
- **WHEN** a session event includes raw audio, an API key, a full endpoint URL, or target application text
- **THEN** none of these are recorded in any diagnostics timeline, developer or otherwise

#### Scenario: User copies local diagnostics
- **WHEN** developer mode is enabled and the user invokes the copy action for local session diagnostics
- **THEN** the UI copies only the already-filtered local diagnostics timeline to the clipboard and does not trigger any upload or file persistence

