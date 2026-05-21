## 1. Realtime Join Behavior

- [ ] 1.1 Add a named pause-spacing threshold constant/config seam for realtime segment joins.
- [ ] 1.2 Extend realtime transcript accumulation to track the gap between completed turn segments.
- [ ] 1.3 Replace the current segment join call with a pause-aware helper that preserves existing behavior for short pauses and inserts one ASCII space for threshold-or-longer pauses.
- [ ] 1.4 Ensure pause-aware spacing applies only to realtime turn segment accumulation, not batch or single-response transcript paths.

## 2. Diagnostics

- [ ] 2.1 Add privacy-safe pause-spacing decision metadata where the current diagnostics model naturally supports it, or keep implementation-local counters if no suitable diagnostics field exists.
- [ ] 2.2 Verify diagnostics never store raw audio, transcript body, clipboard payload, API key, or target application text for pause-spacing decisions.

## 3. Tests and Validation

- [ ] 3.1 Add Rust tests for short-pause CJK behavior preserving the existing join.
- [ ] 3.2 Add Rust tests for threshold-or-longer CJK pauses inserting one ASCII space.
- [ ] 3.3 Add Rust tests confirming long pauses do not infer punctuation or newlines.
- [ ] 3.4 Run targeted Rust tests for the capture/realtime transcript join behavior.
- [ ] 3.5 Run `openspec validate add-pause-aware-transcript-spacing --strict`.
