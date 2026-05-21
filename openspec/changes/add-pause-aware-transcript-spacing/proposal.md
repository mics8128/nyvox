## Why

Realtime dictation can split a single held recording into multiple completed turn segments. Today Nyvox joins those segments mostly by character type, so a long speaking pause between two CJK phrases can still produce one glued string that is harder to read and edit.

Users expect a noticeably long pause to act like a lightweight word boundary, especially for chat, issue comments, and AI prompts. We should fix the join behavior without adding automatic punctuation or changing batch recognition output.

## What Changes

- Add pause-aware spacing when realtime/streaming turn segments are joined.
- Keep the existing join behavior for short pauses.
- When the pause between completed segments reaches a fixed threshold, join with exactly one ASCII space.
- Do not infer commas, periods, newlines, or other punctuation from pauses.
- Keep spoken punctuation behavior unchanged: explicit spoken tokens such as "comma", "period", "new line", "逗號", and "句號" may still be converted by post-processing.
- Record privacy-safe diagnostics for pause-spacing decisions without storing raw audio or transcript bodies.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `voice-recognition-runtime`: realtime completed turn segments SHALL be joined using pause-aware spacing, preserving current behavior for short pauses and inserting one space for pauses at or above the configured threshold.
- `streaming-voice-input-performance`: realtime diagnostics SHALL record pause-spacing decision metadata without transcript text, raw audio, API keys, or target application content.

## Impact

- `src-tauri/src/capture.rs`: track the timing gap between realtime completed segments and replace the current character-only segment join with a pause-aware join helper.
- `crates/nyvox-core` or capture runtime configuration: add a named pause spacing threshold with a conservative default, initially around 1000 ms.
- Diagnostics: add a privacy-safe event/count or last-decision summary such as pause bucket and join decision, not transcript content.
- Tests: cover short CJK joins, long CJK joins with a space, existing non-CJK spacing, and punctuation/whitespace edge cases.
- Non-goals: automatic punctuation insertion, newline insertion, batch transcript changes, editable vocabulary/history behavior, or storing transcript logs.
