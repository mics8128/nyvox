## MODIFIED Requirements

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
