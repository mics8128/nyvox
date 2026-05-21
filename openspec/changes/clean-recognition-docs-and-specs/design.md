## Context

Nyvox now has implemented capture, recognition, realtime streaming, HUD, insertion, and settings paths. Some supporting docs and comments still describe implemented paths as future-only work, and archived specs still contain generated Purpose placeholders.

## Goals / Non-Goals

**Goals:**

- Remove or refresh stale source-of-truth material that contradicts current behavior.
- Make existing OpenSpec capability specs readable by replacing generated Purpose placeholders.
- Keep the change limited to documentation, comments, and source-of-truth hygiene.

**Non-Goals:**

- No runtime behavior changes.
- No recognition API, capture, insertion, or UI contract changes.
- No cleanup of test helper API boundaries such as `nyvox_core::mocks`.

## Decisions

- Delete obsolete standalone docs instead of rewriting them when they are unreferenced and conflict with current specs. Alternative considered: keep and update the document, but duplicated recognition contract docs would drift again.
- Treat spec Purpose text as canonical capability summary, not as requirements. Alternative considered: add requirement deltas for every capability, but that would create noisy archive churn without behavior changes.
- Keep code edits to comments only. Alternative considered: include `mocks` module restructuring, but that has API/test blast radius and should be handled separately.

## Risks / Trade-offs

- Removing an unreferenced document may surprise someone who knew the path manually. Mitigation: current behavior remains covered by README, code, and OpenSpec specs.
- Purpose text is descriptive and not validated semantically. Mitigation: keep each Purpose short and grounded in existing requirements in the same spec.
