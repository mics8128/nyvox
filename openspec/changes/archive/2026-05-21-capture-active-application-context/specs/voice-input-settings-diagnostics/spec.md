## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, active-window-title sharing, capture limits, output mode, developer mode, the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint.

#### Scenario: Settings saved
- **WHEN** the user changes voice input settings
- **THEN** the system persists the settings and applies them to new voice sessions

#### Scenario: Invalid setting value
- **WHEN** a persisted setting is missing, invalid, or unsupported on the current platform
- **THEN** the system falls back to a safe default and reports the setting issue

#### Scenario: Older settings file without new fields
- **WHEN** a settings file predating this change is loaded (no path preference, fallback model, realtime session shape, full profile, or active-window-title sharing setting)
- **THEN** the system parses it with safe defaults, treats the endpoint profile as stale, derives a safe active-title sharing default from the current product policy, and re-resolves capability on the next connection without manual user action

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

#### Scenario: Active window title sharing configured
- **WHEN** the user changes whether active window titles may be sent to the remote recognition provider as context
- **THEN** the system persists the choice and applies it to subsequent recognition requests without disabling local context diagnostics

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
