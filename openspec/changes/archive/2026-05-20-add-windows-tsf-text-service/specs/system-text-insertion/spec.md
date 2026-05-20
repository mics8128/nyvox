## MODIFIED Requirements

### Requirement: Windows text insertion
The system SHALL insert finalized text into the active Windows text target when auto-insert mode is selected and the target can receive input. The primary Windows AutoInsert path SHALL use TSF text service commit when available and SHALL NOT read, write, snapshot, restore, or otherwise mutate the clipboard.

#### Scenario: Auto-insert into Windows active target
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, the Nyvox TSF text service is active, and a compatible external text target is focused
- **THEN** the Windows adapter inserts the final text at the current cursor position through TSF and records success without storing the inserted text body

#### Scenario: Windows TSF unavailable
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and the Nyvox TSF text service is not installed, active, reachable, or focused on a compatible target
- **THEN** the Windows adapter returns a stable insertion error, preserves the final text for copy or retry recovery, and does not mutate the clipboard

#### Scenario: Windows active target unavailable
- **WHEN** final text is ready, output mode is auto-insert, Nyvox runs on Windows, and no compatible active text target is available
- **THEN** the Windows adapter returns an insertion target error and preserves the final text for copy or retry recovery

#### Scenario: Windows elevated or protected target
- **WHEN** final text is ready, output mode is auto-insert, and the active Windows target rejects TSF insertion because of secure input, desktop, privilege, or policy restrictions
- **THEN** the Windows adapter returns a stable insertion failure, does not discard the final text, does not mutate the clipboard, and does not claim insertion success

#### Scenario: Windows clipboard-only output
- **WHEN** final text is ready, output mode is clipboard-only, and Nyvox runs on Windows
- **THEN** the Windows adapter copies the final text to the clipboard as the intentional output and does not invoke automatic target insertion

### Requirement: Windows clipboard side-effect isolation
The system SHALL avoid unintended clipboard mutation during Windows automatic insertion. Windows AutoInsert SHALL NOT use clipboard plus paste as an implicit implementation detail when TSF insertion is selected.

#### Scenario: Windows TSF path does not touch clipboard
- **WHEN** the Windows adapter uses TSF under auto-insert mode
- **THEN** the adapter does not read, write, snapshot, restore, or otherwise interact with the clipboard

#### Scenario: Windows paste path requires explicit user action
- **WHEN** Windows TSF AutoInsert fails and a clipboard-based handoff is available
- **THEN** the system requires an explicit user action before copying transcript text to the clipboard or using a paste-based fallback

#### Scenario: Windows clipboard-only output remains intentional
- **WHEN** the active output mode is clipboard-only
- **THEN** the adapter writes the final text to the clipboard as the intentional output and does not snapshot or restore prior clipboard contents
