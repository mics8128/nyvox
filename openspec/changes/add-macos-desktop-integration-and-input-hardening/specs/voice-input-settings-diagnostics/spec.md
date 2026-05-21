## ADDED Requirements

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
