## Context

The developer-only local diagnostics timeline lives in `src-tauri/src/lib.rs`: `UiLocalSessionDiagnosticEvent` events are pushed by `LocalDiagnosticsState::record_session_event`, which is only invoked from `record_local_session_diagnostics` when `developer_mode` is enabled (and the buffer is `clear()`-ed when it is disabled). It is a bounded in-memory ring buffer (80 events) exposed only via the developer-gated `local_session_events` field. The session payload already carries `text`; the timeline previously distilled it to a `text_present` boolean because the spec forbade the transcript body.

## Goals / Non-Goals

**Goals:** let developers see the actual recognized/post-processed text in the dev timeline to debug output formatting; keep the privacy posture intact for everything else.

**Non-Goals:** transcript text in non-developer diagnostics; persisting or uploading the dev transcript text; recording raw audio / API keys / full URLs / target-app text anywhere.

## Decisions

1. **Reuse the existing developer gate.** `record_session_event` only runs under `developer_mode` and the buffer is cleared when it is turned off — so adding `text` is automatically dev-only and ephemeral. No new gating needed.
2. **In-memory only, never persisted or uploaded.** The text lives solely in the ring buffer. The copy action already serializes only the filtered timeline; no file/network path touches it.
3. **Privacy-safe diagnostics unchanged.** The non-developer diagnostics and any aggregate/upload paths keep recording only `text_present`, never the body.
4. **Show both the streaming and final text implicitly.** The timeline records each event's text, so partial events show the raw streaming text and the final event shows the post-processed inserted text — making the effect of post-processing visible.

## Risks / Trade-offs

- **Transcript text in memory during developer mode.** Acceptable and bounded: dev-only, 80-event ring, cleared on developer-mode-off, never written out. Developers opt into this explicitly by enabling developer mode.
- **Spec contract relaxed.** The previous "never the transcript body" applied to the developer timeline too; this change scopes that prohibition to non-developer/persisted/uploaded paths and documents the developer-timeline exception.

## Migration Plan

1. Add `text: Option<String>` to `UiLocalSessionDiagnosticEvent`; populate from the payload in the dev-gated recorder.
2. Mirror the field in the TS type and render it in the developer Diagnostics timeline.
3. Update the `voice-input-settings-diagnostics` spec requirement to permit dev-only transcript text within the stated bounds.
4. Build/typecheck; `openspec validate --strict`.

Rollback: revert the field (the timeline falls back to `text_present` only).
