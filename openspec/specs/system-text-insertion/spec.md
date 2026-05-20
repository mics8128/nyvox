# system-text-insertion Specification

## Purpose
TBD - created by archiving change build-efficient-voice-input. Update Purpose after archive.
## Requirements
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

### Requirement: Clipboard side-effect isolation
The system SHALL avoid mutating the user's clipboard as a side effect of automatic insertion when the user has not selected clipboard-only output.

#### Scenario: Pasteboard fallback save and restore
- **WHEN** the insertion adapter falls back to a pasteboard-based path (such as pasteboard + paste keystroke) under auto-insert mode
- **THEN** the adapter snapshots the existing clipboard contents before writing, restores them within a bounded window after the paste completes, and records the save/restore in diagnostics without storing the clipboard payload

#### Scenario: Restore on insertion failure
- **WHEN** a pasteboard-based insertion path is used and the paste step fails before the user could observe inserted text
- **THEN** the adapter restores the snapshot clipboard contents and surfaces the failure through the standard insertion error path

#### Scenario: Clipboard-only mode bypasses save and restore
- **WHEN** the active output mode is clipboard-only
- **THEN** the adapter writes the final text to the clipboard as the intentional output and does not snapshot or restore prior clipboard contents

#### Scenario: Adapter path that does not touch clipboard
- **WHEN** the insertion adapter uses a path that does not interact with the clipboard, such as a direct keyboard event path
- **THEN** the adapter does not read, write, snapshot, or restore the clipboard

### Requirement: Secure input field protection
The system SHALL detect when the active text target is a secure input field and SHALL refuse to inject text into it.

#### Scenario: Secure input detected before injection
- **WHEN** the platform reports that secure event input or a secure text entry field is active at the moment insertion would occur
- **THEN** the adapter aborts automatic insertion, returns a stable `SecureInputBlocked` error code with preserved final text, and the UI surfaces the block without inserting into the secure field

#### Scenario: Secure input fallback to clipboard prompt
- **WHEN** insertion is blocked because of a secure input field and the user has not opted out of clipboard handoff for blocked-target cases
- **THEN** the system offers a clipboard handoff through the failure recovery surface and requires an explicit user action rather than copying the transcript automatically

#### Scenario: Secure input cleared mid-session
- **WHEN** the secure input state clears before the user retries insertion and the user invokes retry from the failure recovery surface
- **THEN** the adapter retries insertion through its normal path against the now-non-secure target

