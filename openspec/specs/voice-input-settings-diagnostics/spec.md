# voice-input-settings-diagnostics Specification

## Purpose
Defines persisted voice input settings, diagnostics state, developer-only diagnostics, and privacy disclosure behavior.
## Requirements
### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, capture limits, capture VAD backend, output mode, developer mode, the UI locale including Korean (`ko`), the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint unless changed by the user.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Older settings file without new fields
- **WHEN** a settings file predating this change is loaded (no path preference, fallback model, realtime session shape, full profile, or Korean locale support)
- **THEN** the system parses it with safe defaults, treats the endpoint profile as stale, preserves valid supported locale values including `ko`, normalizes unsupported/corrupt locale values safely, and re-resolves capability on the next connection without manual user action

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

#### Scenario: Korean locale configured
- **WHEN** the persisted UI locale is Korean (`ko`)
- **THEN** settings load and save it as a supported locale rather than normalizing it away or reporting an unsupported-locale error

#### Scenario: Persisted VAD backend defaults safely
- **WHEN** an older settings file without a capture VAD backend is loaded
- **THEN** the system defaults the backend to `energy` and saves it on the next settings write

#### Scenario: Developer changes VAD backend
- **WHEN** developer mode is enabled and the user selects `energy`, `webrtc-relaxed`, `webrtc-normal`, or `webrtc-aggressive`
- **THEN** the system persists that value and applies it to newly started voice sessions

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
The system SHALL expose recognition backend status, including configured endpoint host, primary model, batch-fallback model when applicable, credential presence, the resolved endpoint profile (supported paths, realtime session shape, batch-fallback availability), selected upload encoder, provider compatibility, and the active UI locale including Korean.

#### Scenario: Endpoint ready
- **WHEN** the endpoint base URL, API key, and model are configured and a fresh profile exists
- **THEN** diagnostics report the recognition backend as ready and include the supported paths, the realtime session shape, the selected path preference in effect, and the active UI locale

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
The system SHALL collect performance diagnostics for capture, upload encoding, recognition, post-processing, and insertion without storing raw audio by default. Active window titles SHALL be treated as bounded active context: they MAY appear in developer-mode local context diagnostics and copied developer diagnostics, but SHALL NOT be treated as ordinary target application content and SHALL NOT be uploaded automatically except as the explicit active-title context prompt when active-title sharing is enabled.

#### Scenario: Session completes
- **WHEN** a voice input session completes
- **THEN** diagnostics include stage timings, upload encoder name, encoded payload size, first-delta latency when streaming was used, selected backend, sanitized endpoint host, selected model, and final status

#### Scenario: Debug audio disabled
- **WHEN** diagnostics are collected under default settings
- **THEN** raw audio content and target application text content other than the bounded active window title context are not persisted

#### Scenario: Active title context bounded
- **WHEN** active application context diagnostics are collected
- **THEN** diagnostics may include the foreground window title and context prompt delivery metadata, but still exclude page contents, selected text, cursor-near text, document snippets, clipboard contents, raw audio, transcript bodies, and API keys

### Requirement: Remote-recognition user disclosure
The system SHALL clearly disclose in the user interface that audio is sent to a remote OpenAI-compatible endpoint for recognition in the MVP, and that the active window title may also be sent as recognition context when active-window-title sharing is enabled.

#### Scenario: First-run disclosure
- **WHEN** the user opens Nyvox for the first time or has not yet acknowledged remote recognition disclosure
- **THEN** the UI presents a disclosure describing what data leaves the device, including audio and the active window title when active-title sharing is enabled, the configured endpoint host, and a link to privacy details before allowing recognition to start

#### Scenario: Endpoint host displayed during sessions
- **WHEN** a voice session is active or settings are open
- **THEN** the UI displays the sanitized endpoint host so the user can verify where audio and any enabled active-title context are being sent

#### Scenario: Active-title sharing disabled
- **WHEN** active-window-title sharing is disabled
- **THEN** remote-recognition disclosure and diagnostics state that active window titles are not sent to the provider as context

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
The system SHALL provide a developer-mode setting, off by default, that gates advanced diagnostics and implementation-detail fields. With developer mode off, the user-facing UI SHALL show only the essential surfaces; with it on, the Diagnostics section, capture VAD backend selection, and advanced fields SHALL be revealed. Any diagnostic field that is shown SHALL reflect a real persisted or measured value, never a hardcoded placeholder.

#### Scenario: Developer mode off (default)
- **WHEN** developer mode is off
- **THEN** the Diagnostics section is hidden and advanced fields (credential source, upload encoder, realtime endpoint and model, network internals, capability-scan detail, realtime smoke test, last-session detail) are not shown

#### Scenario: Developer mode on
- **WHEN** the user enables developer mode
- **THEN** the Diagnostics section and the advanced fields become visible

#### Scenario: Advanced diagnostics are real, not placeholders
- **WHEN** advanced diagnostics are shown
- **THEN** the provider capability reflects the persisted scan result, and any value that cannot be measured or persisted is omitted rather than displayed as a fixed placeholder

#### Scenario: Diagnostics show selected VAD backend
- **WHEN** developer mode is enabled and diagnostics are loaded
- **THEN** diagnostics show the persisted capture VAD backend as part of capture/runtime status

#### Scenario: Diagnostics are grouped
- **WHEN** developer diagnostics are displayed
- **THEN** provider, capture, hotkey, insertion, permissions, and recent-session information are grouped into readable sections instead of a single unstructured field dump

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
The system SHALL provide a bounded local diagnostics timeline for recent voice-session metadata only when developer mode is enabled. The timeline SHALL be in-memory by default, SHALL NOT be uploaded automatically, and SHALL NOT store raw audio, transcript content, API keys, full endpoint URLs, or target application text other than bounded active window title context and context prompt delivery metadata.

#### Scenario: Developer mode records session metadata
- **WHEN** developer mode is enabled and a non-audio-level session event is dispatched
- **THEN** diagnostics record privacy-safe metadata including event kind, HUD state, sequence, text presence, sanitized endpoint host when available, stable error/message codes, dropped audio-level event count, bounded active context, and active-title prompt delivery metadata

#### Scenario: Developer mode disabled
- **WHEN** developer mode is disabled
- **THEN** the local diagnostics timeline is cleared, no new session metadata is collected, and the Diagnostics UI does not expose the timeline

#### Scenario: Privacy-sensitive fields omitted
- **WHEN** a session event includes transcript text, provider configuration data, or target application data beyond bounded active context
- **THEN** the local diagnostics timeline records only whether text was present, any sanitized host already allowed for diagnostics, bounded active context fields, and prompt delivery metadata, never the transcript body, audio, API key, full endpoint URL, selected text, clipboard contents, or page/document body

#### Scenario: User copies local diagnostics
- **WHEN** developer mode is enabled and the user invokes the copy action for local session diagnostics
- **THEN** the UI copies only the already-filtered local diagnostics timeline to the clipboard and does not trigger any upload or file persistence

### Requirement: Active context developer diagnostics
The diagnostics UI SHALL expose active application context details in developer mode for the most recent bounded local sessions. The diagnostics SHALL show what context was captured, what title prompt was built, whether the prompt was sent, and why it was omitted when it was not sent. With developer mode off, these advanced context diagnostics SHALL remain hidden.

#### Scenario: Developer mode shows captured context
- **WHEN** developer mode is enabled and local session diagnostics are available
- **THEN** diagnostics show the captured app name, app identity, process id, window title, focused role/subrole, capture status, and fallback reason when present

#### Scenario: Developer mode shows prompt delivery
- **WHEN** developer mode is enabled and a session attempted recognition
- **THEN** diagnostics show recognition model, recognition path, realtime shape when applicable, prompt support, context prompt sent status, exact sent context prompt text when sent, and omission reason when not sent

#### Scenario: Developer mode off hides context diagnostics
- **WHEN** developer mode is disabled
- **THEN** the diagnostics UI hides active application context fields and clears bounded local session context diagnostics according to the existing developer-diagnostics gating behavior

#### Scenario: Copy diagnostics includes exact prompt context
- **WHEN** the user copies local session diagnostics in developer mode
- **THEN** the copied JSON includes the exact active-title prompt fragment that was sent, or a null prompt plus omission reason when no fragment was sent

### Requirement: Context diagnostics remain privacy-bounded
The system SHALL keep active context diagnostics bounded to L1/L2 metadata and prompt-delivery state. Diagnostics SHALL NOT include page contents, selected text, cursor-near text, document snippets, clipboard contents, raw audio, transcript bodies, API keys, or full target application content.

#### Scenario: Rich target text excluded from diagnostics
- **WHEN** a local session is recorded in developer diagnostics
- **THEN** copied and displayed diagnostics exclude selected text, focused field value, page body, document body, clipboard contents, and transcript body

#### Scenario: Window title is visible as context
- **WHEN** a window title was captured for a session
- **THEN** developer diagnostics may display and copy that title as the bounded context value used for prompt delivery

#### Scenario: Prompt-unsupported path is visible
- **WHEN** the active recognition path is realtime continuous or manual-low-delay
- **THEN** diagnostics explicitly show that context prompts were not sent because the path does not support prompt fields

### Requirement: Korean formatting defaults
The system SHALL treat Korean (`ko`, including OS variants such as `ko-KR`) as a supported UI locale but not as a Chinese output-formatting locale. Locale-derived defaults for Korean SHALL keep output script normalization Off, Chinese auto-spacing Off, punctuation width Off, and other Chinese-only formatting disabled unless the user explicitly opts in.

#### Scenario: Korean locale defaults are pass-through
- **WHEN** an older settings file is loaded with Korean as the active locale and no output-formatting fields
- **THEN** the system defaults output script to Off, auto spacing to Off, punctuation width to Off, and does not enable Chinese-only formatting

#### Scenario: Korean user explicitly enables formatting
- **WHEN** a Korean-locale user explicitly enables a Chinese output-formatting option
- **THEN** the system persists and applies that explicit setting rather than blocking it because the active locale is Korean
