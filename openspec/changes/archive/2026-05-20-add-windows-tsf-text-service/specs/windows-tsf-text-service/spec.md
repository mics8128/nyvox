## ADDED Requirements

### Requirement: TSF text service registration
The system SHALL provide a Windows TSF text service registration path for Nyvox.

#### Scenario: Register TSF text service
- **WHEN** the user or installer invokes the Nyvox TSF registration action on Windows
- **THEN** the system registers the Nyvox COM text service and a Nyvox language profile with TSF

#### Scenario: Unregister TSF text service
- **WHEN** the user or uninstaller invokes the Nyvox TSF unregister action on Windows
- **THEN** the system removes the Nyvox TSF language profile and COM text service registration without leaving stale Nyvox profiles behind

#### Scenario: Report TSF registration status
- **WHEN** diagnostics request TSF status on Windows
- **THEN** the system reports whether the Nyvox TSF COM server, language profile, and architecture-specific component are registered

### Requirement: TSF activation and focused context tracking
The Nyvox TSF text service SHALL track TSF activation and the currently writable focused text context.

#### Scenario: Text service activated
- **WHEN** TSF activates the Nyvox text service
- **THEN** the service stores its thread manager and client identifier and becomes eligible to receive Nyvox transcript commit requests

#### Scenario: Text service deactivated
- **WHEN** TSF deactivates the Nyvox text service
- **THEN** the service releases TSF references, stops accepting new commit requests for that instance, and reports inactive status

#### Scenario: Focused context unavailable
- **WHEN** Nyvox requests a transcript commit but no writable TSF context is focused
- **THEN** the service rejects the request with a stable target-missing or target-lost error and does not discard the transcript

### Requirement: TSF transcript commit
The Nyvox TSF text service SHALL commit finalized transcript text into the focused text target through a TSF read-write edit session.

#### Scenario: Commit transcript at selection
- **WHEN** the Nyvox app sends finalized transcript text to an active TSF service instance with a writable focused context
- **THEN** the service requests a read-write edit session and inserts the transcript at the current selection or insertion point

#### Scenario: Empty transcript skipped
- **WHEN** the Nyvox app sends an empty transcript to the TSF service
- **THEN** the service skips insertion and reports an empty-input result without modifying the target

#### Scenario: Read-only edit session
- **WHEN** the focused TSF context is read-only or refuses a read-write edit session
- **THEN** the service returns a stable insertion failure and preserves the transcript for Nyvox recovery UI

#### Scenario: Secure or protected target
- **WHEN** the focused target is secure, protected, elevated, on another desktop, or otherwise refuses TSF commit
- **THEN** the service returns a stable blocked-target failure and does not claim success

### Requirement: TSF IPC handoff
The Nyvox app SHALL communicate with the TSF service through a local IPC protocol that preserves request identity and avoids storing transcript content in diagnostics.

#### Scenario: Commit request sent
- **WHEN** Windows AutoInsert has finalized transcript text and TSF insertion is enabled
- **THEN** the Nyvox app sends a local commit request containing a correlation identifier and the transcript text to the active TSF service instance

#### Scenario: Commit response received
- **WHEN** the TSF service completes or rejects a commit request
- **THEN** it returns a response with the same correlation identifier, success state, stable error category if any, and no transcript body in diagnostic fields

#### Scenario: IPC timeout
- **WHEN** the TSF service does not respond within the configured insertion timeout
- **THEN** the Nyvox app reports a stable insertion timeout or target-lost error and preserves the transcript for recovery

### Requirement: TSF verification tooling
The system SHALL include developer verification tooling for TSF registration, activation, IPC, and insertion before installer integration is treated as complete.

#### Scenario: Registration smoke test
- **WHEN** a developer runs the TSF registration status tool
- **THEN** it reports whether COM registration, TSF language profile registration, and architecture match are healthy

#### Scenario: Insertion smoke test
- **WHEN** a developer focuses a supported Windows text target and sends a test phrase through Nyvox TSF tooling
- **THEN** the phrase is inserted through TSF and the tool reports success, failure code, and elapsed time without logging the phrase body
