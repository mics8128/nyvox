# system-text-insertion Specification

## Purpose
Defines platform text insertion behavior for final recognized text, including clipboard-only and unavailable-target fallbacks.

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

### Requirement: Windows text insertion
The system SHALL insert finalized text into the active Windows text target when auto-insert mode is selected and the target can receive input. The primary Windows AutoInsert path SHALL use native Windows Unicode input events and SHALL NOT require TSF registration or read, write, snapshot, restore, or otherwise mutate the clipboard.

#### Scenario: Auto-insert into Windows active target
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and a compatible external text target is focused
- **THEN** the Windows adapter inserts the final text at the current cursor position through native Unicode input events and records success without storing the inserted text body

#### Scenario: App final transcript uses native injection path
- **WHEN** the Nyvox Windows app produces final transcript text while AutoInsert is enabled and a compatible external text target is focused
- **THEN** the production AutoInsert path sends the transcript through native Windows text input injection rather than TSF, clipboard, or a test-only insertion path

#### Scenario: Windows native injection unavailable
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and the focused target cannot receive native Unicode input events
- **THEN** the Windows adapter returns a stable insertion error, preserves the final text for copy or retry recovery, and does not mutate the clipboard

#### Scenario: Windows active target unavailable
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and no compatible active text target is available
- **THEN** the Windows adapter returns an insertion target error and preserves the final text for copy or retry recovery

#### Scenario: Windows elevated or protected target
- **WHEN** final text is ready, output mode is auto-insert, and the active Windows target rejects native input injection because of secure input, desktop, privilege, or policy restrictions
- **THEN** the Windows adapter returns a stable insertion failure, does not discard the final text, does not mutate the clipboard, and does not claim insertion success

#### Scenario: Windows clipboard-only output
- **WHEN** final text is ready, output mode is clipboard-only, and Nyvox runs on Windows
- **THEN** the Windows adapter copies the final text to the clipboard as the intentional output and does not invoke automatic target insertion

### Requirement: Windows clipboard side-effect isolation
The system SHALL avoid unintended clipboard mutation during Windows automatic insertion. Windows AutoInsert SHALL NOT use clipboard plus paste as an implicit implementation detail when native Unicode input injection is selected.

#### Scenario: Windows native injection path does not touch clipboard
- **WHEN** the Windows adapter uses native Unicode input injection under auto-insert mode
- **THEN** the adapter does not read, write, snapshot, restore, or otherwise interact with the clipboard

#### Scenario: Windows paste path requires explicit user action
- **WHEN** Windows AutoInsert fails and a clipboard-based handoff is available
- **THEN** the system requires an explicit user action before copying transcript text to the clipboard or using a paste-based fallback

#### Scenario: Windows clipboard-only output remains intentional
- **WHEN** the active output mode is clipboard-only
- **THEN** the adapter writes the final text to the clipboard as the intentional output and does not snapshot or restore prior clipboard contents

#### Scenario: App E2E diagnostics exclude clipboard mutation
- **WHEN** a Windows app-level AutoInsert smoke test succeeds through native Unicode input injection
- **THEN** diagnostics report the native input adapter path and do not report clipboard save, restore, paste, or implicit handoff activity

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

### Requirement: macOS AutoInsert uses direct Unicode event insertion first
The system SHALL treat macOS AutoInsert as a direct insertion flow that attempts CGEvent Unicode text insertion before any clipboard-mediated recovery path.

#### Scenario: Direct macOS insertion succeeds
- **WHEN** final text is ready, Nyvox runs on macOS, the target is external, and AutoInsert is allowed
- **THEN** Nyvox inserts the text through the direct Unicode event path, reports success, and does not read, write, snapshot, restore, or otherwise mutate the clipboard

#### Scenario: Direct macOS insertion blocked
- **WHEN** direct macOS insertion is blocked by missing Accessibility permission, Secure Input, unavailable target, or another stable platform error
- **THEN** Nyvox preserves the final text, reports a stable failure, and shows recovery actions instead of silently copying to the clipboard

#### Scenario: User-initiated macOS recovery
- **WHEN** the user explicitly chooses copy or retry after macOS AutoInsert failure
- **THEN** copy writes the preserved text to the clipboard intentionally, and retry may use pasteboard plus paste with save/restore isolation

### Requirement: macOS insertion path diagnostics
The system SHALL record the macOS insertion path used for each final text attempt without storing inserted text or clipboard payloads.

#### Scenario: Direct path recorded
- **WHEN** macOS direct Unicode event insertion is attempted
- **THEN** diagnostics record the adapter path as direct Unicode event insertion, the elapsed time, and the success or stable failure category without transcript content

#### Scenario: Clipboard recovery path recorded
- **WHEN** the user invokes a clipboard copy or pasteboard retry recovery action
- **THEN** diagnostics record that the clipboard path was user-initiated and include save/restore counters when applicable without storing clipboard contents

#### Scenario: Clipboard not used by AutoInsert success
- **WHEN** macOS AutoInsert succeeds through direct insertion
- **THEN** diagnostics show no clipboard save, restore, paste, or implicit handoff activity for that session

### Requirement: macOS insertion compatibility verification
The system SHALL maintain manual compatibility evidence for representative macOS text targets before treating the macOS AutoInsert path as release-ready.

#### Scenario: Representative app matrix
- **WHEN** macOS release readiness is evaluated
- **THEN** verification records direct insertion behavior for Safari text fields, Notes, Slack or another Electron chat app, VS Code, and Terminal

#### Scenario: Known incompatible target
- **WHEN** a target app ignores or rejects direct Unicode event insertion
- **THEN** the compatibility record documents the failure mode and Nyvox preserves the final text for recovery rather than claiming successful insertion
