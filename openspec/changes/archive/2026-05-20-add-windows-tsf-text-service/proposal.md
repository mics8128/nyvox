## Why

Windows AutoInsert currently relies on a clipboard-plus-paste implementation detail. That conflicts with the desired Windows input-method path because transient transcript text can touch clipboard managers and does not behave like a native text service.

Nyvox should gain a Windows TSF text service path so finalized transcripts can be committed through the focused text context without reading or writing the clipboard.

## What Changes

- Add a Windows TSF Text Input Processor (TIP) component that can register as a Nyvox text service.
- Add a local IPC bridge between the Nyvox desktop app and the active TSF service instance.
- Update Windows AutoInsert to prefer TSF commit when the service is installed and active.
- Preserve final text and report stable insertion errors when TSF is unavailable, inactive, blocked by the target, or cannot obtain a read-write edit session.
- Keep clipboard-only as an explicit user-selected output mode; AutoInsert SHALL NOT silently fall back to clipboard mutation.

## Capabilities

### New Capabilities
- `windows-tsf-text-service`: Covers TSF service registration, activation, focused-context tracking, IPC handoff, and transcript commit behavior.

### Modified Capabilities
- `system-text-insertion`: Windows AutoInsert gains a TSF-backed path that does not touch the clipboard.
- `windows-platform-runtime`: Windows diagnostics and readiness gain TSF installation/activation/reporting behavior.

## Impact

- New Windows-only TSF component, likely built as a COM DLL/TIP.
- New Windows IPC boundary between `nyvox-platform-windows` and the TSF component.
- Windows installer/build changes for COM registration, language profile registration, and cleanup.
- Windows insertion diagnostics, readiness reporting, and manual verification docs.
