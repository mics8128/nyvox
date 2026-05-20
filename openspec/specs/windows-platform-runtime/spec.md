# windows-platform-runtime Specification

## Purpose
TBD - created by archiving change add-windows-platform-layer. Update Purpose after archive.
## Requirements
### Requirement: Windows platform adapter is selected at runtime build
The system SHALL compile and launch on Windows using a Windows platform adapter instead of macOS-only platform symbols.

#### Scenario: Windows build selects Windows adapter
- **WHEN** Nyvox is built for Windows
- **THEN** the Tauri shell uses Windows readiness, insertion, permission remediation, and retry-insertion implementations without linking macOS frameworks or invoking macOS-only commands

#### Scenario: macOS build remains unchanged
- **WHEN** Nyvox is built for macOS
- **THEN** the Tauri shell continues to use the macOS platform adapter and preserves existing macOS readiness, permission request, and insertion behavior

#### Scenario: Unsupported platform build
- **WHEN** Nyvox is built for an unsupported desktop platform
- **THEN** platform-specific operations fail closed with stable unsupported-platform errors rather than silently claiming readiness

### Requirement: Windows credential storage is OS-backed in release builds
The system SHALL store API keys through the platform credential store on Windows release builds and SHALL NOT persist API keys to plain settings files.

#### Scenario: Windows credential store available
- **WHEN** the user saves an API key on Windows and the release credential store is reachable
- **THEN** the key is written through the OS-backed credential integration under a Nyvox-scoped service identifier and excluded from exported settings or diagnostics

#### Scenario: Windows credential store unavailable
- **WHEN** the Windows credential store integration fails
- **THEN** the system refuses to persist the API key, surfaces `CredentialStorageUnavailable`, and does not fall back to a plain configuration file in release builds

#### Scenario: Debug credential storage remains explicit
- **WHEN** Nyvox runs in a debug build
- **THEN** the existing development credential path MAY be used, and the UI SHALL indicate a development credential source without exposing the key value

### Requirement: Windows readiness diagnostics use Windows remediation
The system SHALL report Windows readiness using stable diagnostic fields and Windows-appropriate remediation guidance.

#### Scenario: Windows microphone and device ready
- **WHEN** microphone access is available and an input device can be opened on Windows
- **THEN** diagnostics report microphone/input readiness as healthy

#### Scenario: Windows microphone unavailable
- **WHEN** microphone privacy settings, OS policy, or device failure prevents capture on Windows
- **THEN** diagnostics report the stable microphone or device error and provide Windows remediation text rather than macOS System Settings links

#### Scenario: Windows hotkey unavailable
- **WHEN** the configured global hotkey cannot be registered on Windows
- **THEN** diagnostics record the hotkey failure, the runtime falls back to the default registrable chord, and the app still launches

#### Scenario: Windows insertion blocked by target privilege
- **WHEN** the active target cannot receive injected input because of foreground-target, desktop, or integrity-level restrictions
- **THEN** diagnostics report insertion as blocked with a stable error and preserve any final transcript for recovery

### Requirement: Windows native insertion diagnostics
The system SHALL report native Windows text insertion readiness separately from microphone, hotkey, credential, and generic insertion readiness.

#### Scenario: Native insertion ready
- **WHEN** Nyvox runs on Windows and a foreground text target is available for injected Unicode input
- **THEN** diagnostics report Windows AutoInsert readiness as healthy and identify the backend as `sendinput-unicode`

#### Scenario: Native insertion target missing
- **WHEN** Nyvox runs on Windows and no foreground insertion target is available
- **THEN** diagnostics report Windows AutoInsert readiness as unavailable with guidance to focus a writable text target

#### Scenario: Native insertion clipboard-free
- **WHEN** Nyvox reports Windows native insertion diagnostics
- **THEN** diagnostics state that automatic insertion is clipboard-free

