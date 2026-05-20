## MODIFIED Requirements

### Requirement: Platform adapter abstraction
The system SHALL isolate platform-specific insertion behavior behind a common adapter interface, with macOS and Windows adapters selected for their respective desktop builds.

#### Scenario: macOS adapter selected
- **WHEN** Nyvox runs on macOS
- **THEN** the system uses the configured macOS insertion adapter without changing core recognition behavior

#### Scenario: Windows adapter selected
- **WHEN** Nyvox runs on Windows
- **THEN** the system uses the configured Windows insertion adapter without changing core recognition behavior

#### Scenario: Windows adapter unavailable
- **WHEN** Nyvox runs on Windows but the Windows adapter cannot perform automatic insertion for the active target
- **THEN** the system returns a stable insertion error, preserves the final text, and surfaces the same error in diagnostics

## ADDED Requirements

### Requirement: Windows text insertion
The system SHALL insert finalized text into the active Windows text target when auto-insert mode is selected and the target can receive input.

#### Scenario: Auto-insert into Windows active target
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and a compatible external text target is active
- **THEN** the Windows adapter inserts the final text at the current cursor position and records success without storing the inserted text body

#### Scenario: Windows active target unavailable
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and no compatible active text target is available
- **THEN** the Windows adapter returns an insertion target error and preserves the final text for copy or retry recovery

#### Scenario: Windows elevated or protected target
- **WHEN** final text is ready, output mode is auto-insert, and the active Windows target rejects injected input because of desktop, privilege, or policy restrictions
- **THEN** the Windows adapter returns a stable insertion failure, does not discard the final text, and does not claim insertion success

#### Scenario: Windows clipboard-only output
- **WHEN** final text is ready, output mode is clipboard-only, and Nyvox runs on Windows
- **THEN** the Windows adapter copies the final text to the clipboard as the intentional output and does not invoke automatic target insertion

### Requirement: Windows clipboard side-effect isolation
The system SHALL avoid unintended clipboard mutation when the Windows auto-insert path uses clipboard plus paste as an implementation detail.

#### Scenario: Windows paste path saves and restores clipboard
- **WHEN** the Windows adapter uses clipboard plus paste under auto-insert mode
- **THEN** the adapter snapshots the existing clipboard contents where available, writes the final text, performs paste, restores the snapshot within a bounded window, and records save/restore counters without storing the clipboard payload

#### Scenario: Windows paste fails before insertion
- **WHEN** the Windows adapter uses clipboard plus paste and the paste step fails before inserted text can be observed
- **THEN** the adapter attempts to restore the prior clipboard contents and returns a stable insertion error with preserved final text

#### Scenario: Windows clipboard unavailable
- **WHEN** the Windows clipboard is locked or unavailable during automatic insertion
- **THEN** the adapter fails through the standard insertion error path, preserves the final text, and records no clipboard payload

