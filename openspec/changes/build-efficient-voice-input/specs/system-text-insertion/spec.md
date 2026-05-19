## ADDED Requirements

### Requirement: Active target text insertion
The system SHALL insert finalized text into the currently active text target through a platform text insertion adapter when the selected output mode requires automatic insertion.

#### Scenario: Auto-insert mode with active text field available
- **WHEN** final text is ready, output mode is auto-insert, and the operating system reports an active text target
- **THEN** the system inserts the final text at the current cursor position

#### Scenario: Clipboard-only mode selected
- **WHEN** final text is ready and output mode is clipboard-only
- **THEN** the system copies the final text to the clipboard and does not invoke the platform text insertion adapter

#### Scenario: No active text target
- **WHEN** final text is ready, output mode is auto-insert, and no active text target is available
- **THEN** the system returns an insertion target error and does not discard the final text

### Requirement: Platform adapter abstraction
The system SHALL isolate platform-specific insertion behavior behind a common adapter interface, with macOS as the first supported platform.

#### Scenario: macOS adapter selected
- **WHEN** Nyvox runs on macOS
- **THEN** the system uses the configured macOS insertion adapter without changing core recognition behavior

#### Scenario: Windows runtime in MVP
- **WHEN** Nyvox runs on Windows in the MVP build
- **THEN** the system uses a Windows stub adapter that returns a `PlatformNotSupportedYet` error on insertion attempts and surfaces the same error in diagnostics

### Requirement: Insertion safety and recovery
The system SHALL avoid silent data loss when insertion fails.

#### Scenario: Insertion fails
- **WHEN** the platform adapter fails to insert text
- **THEN** the system returns the final text with a stable error code so the UI can offer copy and retry actions

#### Scenario: Empty text insertion requested
- **WHEN** the post processor returns empty final text
- **THEN** the system skips platform insertion and marks the session completed without inserted content

#### Scenario: Focus lost between recognition and insertion
- **WHEN** the active text target changes or becomes unavailable between recognition completion and insertion
- **THEN** the system reports a target-lost error, places the final text on the clipboard, and notifies the UI so the user can paste manually

### Requirement: Insertion diagnostics
The system SHALL record insertion success, failure category, and adapter timing without storing sensitive target content.

#### Scenario: Successful insertion recorded
- **WHEN** text insertion succeeds
- **THEN** diagnostics include adapter type, elapsed time, and success status

#### Scenario: Failed insertion recorded
- **WHEN** text insertion fails
- **THEN** diagnostics include adapter type, stable error code, and elapsed time without recording the inserted text body
