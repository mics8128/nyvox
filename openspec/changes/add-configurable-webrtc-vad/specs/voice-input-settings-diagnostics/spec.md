## MODIFIED Requirements

### Requirement: Voice input settings
The system SHALL provide persistent settings for hotkey behavior, activation mode, OpenAI-compatible endpoint (with a custom-endpoint toggle), a primary recognition model selected from the catalog/discovery, a batch-fallback model used when the primary model has no batch path, a recognition path preference, recognition prompt, capture limits, capture VAD backend, output mode, developer mode, the UI locale including Korean (`ko`), the persisted endpoint profile (supported paths + realtime session shape + batch-fallback availability + measured-against config), onboarding completion, and remote-disclosure acknowledgement. The system SHALL NOT expose a backend selector, a separate realtime-model setting, a user-facing partial-transcript toggle, or a language-profile selector; live preview follows the resolved path and language guidance is expressed through the recognition prompt, which SHALL default to a Traditional-Chinese hint unless changed by the user.

#### Scenario: Persisted VAD backend defaults safely
- **WHEN** an older settings file without a capture VAD backend is loaded
- **THEN** the system defaults the backend to `energy` and saves it on the next settings write

#### Scenario: Developer changes VAD backend
- **WHEN** developer mode is enabled and the user selects `energy`, `webrtc-relaxed`, `webrtc-normal`, or `webrtc-aggressive`
- **THEN** the system persists that value and applies it to newly started voice sessions

### Requirement: Developer diagnostics mode
The system SHALL provide a developer-mode setting, off by default, that gates advanced diagnostics and implementation-detail fields. With developer mode off, the user-facing UI SHALL show only the essential surfaces; with it on, the Diagnostics section, capture VAD backend selection, and advanced fields SHALL be revealed. Any diagnostic field that is shown SHALL reflect a real persisted or measured value, never a hardcoded placeholder.

#### Scenario: Diagnostics show selected VAD backend
- **WHEN** developer mode is enabled and diagnostics are loaded
- **THEN** diagnostics show the persisted capture VAD backend as part of capture/runtime status

#### Scenario: Diagnostics are grouped
- **WHEN** developer diagnostics are displayed
- **THEN** provider, capture, hotkey, insertion, permissions, and recent-session information are grouped into readable sections instead of a single unstructured field dump
