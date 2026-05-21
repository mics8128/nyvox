## Context

Realtime recognition accumulates transcript text in `src-tauri/src/capture.rs::RealtimeTranscriptState`. Completed turn segments are joined by `join_transcript_segments(left, right)`, which trims both sides and inserts a space only when neither side is CJK. That keeps normal Chinese short-turn output compact, but it loses the user's pause signal: a long pause between two Chinese phrases is still glued together.

The post-processor already handles explicit spoken punctuation tokens and punctuation spacing cleanup. This change must not become automatic punctuation inference; it is only a realtime segment spacing rule.

## Goals / Non-Goals

**Goals:**

- Preserve current segment joining for short pauses.
- Insert exactly one ASCII space when the gap between completed realtime segments is at or above a named threshold.
- Keep the behavior deterministic and easy to tune.
- Keep diagnostics privacy-safe by recording decision metadata, not transcript text.

**Non-Goals:**

- Adding commas, periods, question marks, or newlines based on pause duration.
- Changing batch/SSE final transcript text that arrives as one provider response.
- Storing raw audio, transcript logs, or target-app text.
- Building vocabulary/history learning or user correction workflows.

## Decisions

1. **Track pause metadata in the realtime transcript accumulator.**
   `RealtimeTranscriptState` records when the last completed segment was observed. When a later segment is completed, the elapsed gap becomes the join pause for `accumulated + completed`.

2. **Named threshold, fixed default.**
   Add a single named runtime constant/config seam such as `PAUSE_SPACE_THRESHOLD` with an initial default around 1000 ms. Pauses shorter than the threshold use the current character-aware join. Pauses at or above the threshold use a single-space join.

3. **Space-only long-pause behavior.**
   A long pause never inserts punctuation or newlines. It only ensures one word-boundary space unless one side is empty or whitespace already provides the boundary. Existing post-processing may still remove spaces before explicit punctuation, so obvious outputs like `hello ,` do not persist.

4. **Do not require transcript logs.**
   The join decision can be made online from segment timing. Diagnostics should record counts or last-decision metadata such as `pause_ms`, `pause_bucket`, and `join_decision`, but not the left/right transcript text.

5. **Limit scope to realtime turn segment joins.**
   Batch recognition and multipart SSE final responses remain provider/post-processor output. SSE partials do not have reliable inter-turn pause boundaries in the current model, so they are not part of this first change.

## Risks / Trade-offs

- **Extra spaces in Chinese output** -> Mitigated by only applying the rule after a noticeable pause threshold and preserving current CJK behavior for short pauses.
- **Provider event timing is not exactly speech timing** -> Acceptable for MVP because the issue appears at segment boundaries; if needed, later changes can use provider speech-start/speech-stop timestamps where available.
- **Threshold too sensitive or too conservative** -> Kept as a named seam so the default can move from 1000 ms to 1200 ms or similar without changing the algorithm.
- **Diagnostics accidentally leak content** -> The implementation must record timing/decision categories only, never segment text.

## Migration Plan

1. Add the pause-aware join helper and tests around `RealtimeTranscriptState`.
2. Wire segment completion timing into the helper.
3. Add privacy-safe diagnostics for join decisions if the current diagnostics model has a natural field; otherwise keep diagnostics limited to debug counters in the runtime for this proposal's first implementation.
4. Validate with Rust tests plus `openspec validate --all --strict`.

Rollback: set the threshold behavior off by routing all joins through the existing character-aware join helper, or revert the capture runtime patch.
