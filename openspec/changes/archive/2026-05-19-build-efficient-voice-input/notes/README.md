# External Interface Verification Notes

This directory holds the verification notes required by tasks 1.1a–1.5 of the
`build-efficient-voice-input` change. Each file captures the state of an
external API or platform capability at a known point in time so that downstream
implementation tasks (sections 2–8) have a stable reference and the assumptions
can be re-checked without re-reading every vendor doc.

## When to write a note

- Before implementing any task that consumes an external interface (any OpenAI
  endpoint, macOS Accessibility / CGEvent / pasteboard, Tauri v2 plugins,
  `cpal` capture, VAD crates).
- When an external interface changes, deprecates a field, or returns a new
  error code that affects implementation. Update the existing note rather than
  forking a new file; bump the `Last verified` date.

## Filename convention

`<surface>-<subsurface>.md`, kebab-case, lowercase. Examples:

- `openai-audio-transcriptions-batch.md`
- `openai-audio-transcriptions-sse.md`
- `openai-realtime-transcription.md`
- `macos-cgevent-keyboard-injection.md`
- `macos-pasteboard-insertion.md`
- `macos-secure-input-detection.md`
- `tauri-plugin-global-shortcut.md`
- `tauri-plugin-keyring.md`
- `cpal-coreaudio-capture.md`
- `vad-webrtc-vs-silero.md`

## Required structure

Use `_template.md` as the starting point. Every note must include:

1. Source links to **official documentation** with section anchors where
   possible. Third-party blog posts and community threads may be listed under
   "Additional references" but are not authoritative.
2. `Last verified` date in ISO format (YYYY-MM-DD).
3. The exact API surface used (endpoint URLs, function signatures, header
   names, env vars).
4. Constraints, limits, and quotas that the implementation must respect.
5. Stable error codes and failure modes the implementation must map.
6. Permission, entitlement, or TCC requirements.
7. A minimum smoke test recipe — the smallest reproducible call/command that
   confirms the assumption is still true. Keep it copy-pasteable.
8. Open questions that the note could not resolve. These bubble up to
   `design.md` Open Questions if they block subsequent work.

## How implementation tasks consume notes

- Any task that lists "verified path from task 1.x" reads the corresponding
  note as the source of truth for endpoint URLs, headers, error codes, and
  permission requirements.
- If a note has not been written, that downstream task is blocked. Do not
  improvise from memory or from training-cutoff knowledge.

## Update discipline

- Re-verify a note whenever its `Last verified` date is older than 90 days and
  the surface is on the critical path.
- If a smoke test starts failing, treat the note as stale immediately —
  update or mark as `needs-revisit` before merging dependent code.
