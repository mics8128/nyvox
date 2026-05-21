## Why

Nyvox's recognition and streaming behavior has moved faster than its supporting docs and spec descriptions. Stale "future" wording and placeholder spec purposes make the current source of truth harder to trust when planning or implementing follow-up changes.

## What Changes

- Remove the obsolete standalone OpenAI-compatible recognition document because it is unreferenced and contradicts current realtime and encoder support.
- Replace archived-spec placeholder Purpose text with concise descriptions of the capability each spec owns.
- Refresh stale code comments that still describe the capture runtime and HUD session event path as future-only seams.
- Leave runtime behavior unchanged.

## Capabilities

### New Capabilities

- `project-source-of-truth-hygiene`: Rules for keeping docs, comments, and OpenSpec capability descriptions aligned with current implemented behavior.

### Modified Capabilities

- None. This change only improves documentation and source-of-truth clarity; it does not alter product requirements.

## Impact

- Affected docs: obsolete recognition compatibility document removal.
- Affected specs: Purpose text across existing OpenSpec capability specs.
- Affected code: comments only in the Tauri runtime.
- No API, runtime behavior, data model, or dependency changes.
