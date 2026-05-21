## Why

Debugging output behavior (繁簡 conversion, CJK↔half-width spacing, punctuation) requires seeing the actual recognized/post-processed text. The developer-only local diagnostics timeline currently records only `text_present` (a boolean) and the spec forbids the transcript body, so a developer cannot see what was actually produced — making output bugs hard to diagnose from the diagnostics alone.

This change deliberately relaxes the developer-only timeline to include the transcript text, within strict bounds, and updates the privacy contract to match the implementation.

## What Changes

- In **developer mode only**, the local (in-memory) session diagnostics timeline includes the recognized/post-processed transcript text of each session event, so developers can see the actual output (e.g. verify 軟件 stays 軟件, `82%` gets a space).
- Strictly bounded: the transcript text exists **only in the in-memory developer timeline**, is **cleared when developer mode is disabled**, and is **never persisted to disk or uploaded**. The copy action copies only the already-filtered developer timeline.
- Privacy-safe diagnostics outside the developer timeline continue to record only whether text was present — never the transcript body. Raw audio, API keys, full endpoint URLs, and target-application text are still never recorded anywhere.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `voice-input-settings-diagnostics`: the developer-only local session timeline MAY include the transcript text for debugging, kept in-memory, cleared on developer-mode-off, never persisted or uploaded; non-developer/privacy-safe diagnostics remain text-free.

## Impact

- `src-tauri/src/lib.rs`: `UiLocalSessionDiagnosticEvent` gains `text: Option<String>`, populated from the session payload in `record_session_event` — which runs only inside the developer-mode-gated `record_local_session_diagnostics` (cleared when developer mode is off).
- `ui/src/lib/types.ts`: `UiLocalSessionDiagnosticEvent` gains `text: string | null`.
- `ui/src/settings/sections/DiagnosticsSection.tsx`: render the transcript text per event in the developer timeline.
- Unchanged: privacy-safe diagnostics, persistence, and upload/copy filtering paths (copy still emits only the already-filtered dev timeline).
- Non-goals: including transcript text in non-developer diagnostics; persisting or uploading the developer transcript text; recording raw audio, API keys, full URLs, or target-app text anywhere.
