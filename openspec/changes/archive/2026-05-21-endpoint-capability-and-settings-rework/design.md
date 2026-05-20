## Context

Two recognition probes exist today and neither feeds the runtime:
- `probe_capabilities` (`crates/nyvox-engine-openai/src/lib.rs`) issues two HTTP POSTs (`stream=false`, then `stream=true`) and classifies `batch-only` / `batch+sse`. It hardcodes `realtime_supported = false` and never opens a WebSocket.
- `test_realtime_streaming` opens a real WS, appends silent frames, commits, and returns `verified_realtime` — but the result is ephemeral (shown once, never persisted, never read back).

The runtime ignores both: `begin_recording` always spawns the realtime worker and relies on the WS→batch fallback. `UiDiagnostics` hardcodes `provider_capability="batch+sse"`, `optimized_streaming_status` (only `blocked`/`not_tested`), `network_reachable=true`, `last_session_status="none"`. The settings UI shows implementation trivia and four display-only "settings" (output mode, partial transcripts, language, activation mode) that have no save path.

## Goals / Non-Goals

**Goals:**
- One scan determines the supported recognition ladder (batch / batch+sse / realtime) and is persisted.
- The runtime selects its path from the persisted capability; no per-session re-probe.
- Live preview availability derives from capability, not a user toggle.
- Diagnostics show only real values; everything non-essential is gated behind a developer-mode toggle.
- Genuinely user-facing prefs are real and minimal: editable activation mode, a single recognition Prompts field (language as its placeholder).

**Non-Goals:**
- No new recognition providers or output modes (output mode stays display-only this pass).
- No removal of the runtime WS→batch fallback (`realtime-recognition-fallback`) — it still guards unexpected mid-session failures.
- No change to API-key storage.

## Decisions

**1. One unified capability scan (HTTP + realtime), persisted.**
Fold the realtime probe into `probe_capabilities`: after the existing batch/SSE HTTP checks, attempt a bounded realtime WS open + append + commit (the same shape `test_realtime_streaming` already uses) and set `realtime_supported` from the outcome. The scan returns the highest supported mode. A Tauri command persists `{ capability, measured_endpoint, measured_model, scanned_at }` into settings. Alternatives considered: keep two separate buttons (rejected — the user wants one scan and "設定越簡單越好").

**2. Persisted capability drives the runtime path.**
`begin_recording` reads the stored capability:
- `realtime` → realtime WS worker (today's optimized path) with the existing fallback.
- `batch+sse` / `batch-only` → batch `run_recognition` directly; do not spawn the WS worker (saves a doomed connect).
- `unknown` / stale (measured config ≠ current endpoint+model) → attempt realtime once with fallback (today's behavior), so a skipped scan still works.
Staleness: changing endpoint/model/key invalidates the stored capability (clears it or marks stale), prompting a re-scan; a manual "re-scan" is always available.

**3. Preview follows capability.**
Drop `partial_transcripts` as a user setting. The HUD shows live preview iff the active path is realtime/streaming (i.e. capability supports it). Internally the engine still receives a partial-transcripts flag, derived from capability rather than a stored preference.

**4. Language becomes a prompt placeholder; add a recognition prompt.**
Remove the language enum from the user surface. Add a free-text **Prompts** setting wired to the existing `RecognitionOptions.prompt` seam. Its input placeholder is pre-seeded with a language hint (e.g. "繁體中文，可中英混合…"); the prompt sent to the provider is exactly the field's content, so clearing it sends no language hint. Keep `LanguagePreference` internally at its current default for text post-processing (`TextProfile`) — this change only removes it from the UI, it does not rip it out of core.

**5. Developer mode gates the rest.**
Add `developer_mode: bool` (default false) to settings with a toggle (in About or a small Advanced affordance). Off: the Diagnostics section is hidden and advanced fields are not shown; the user sees General/Recognition/Input/Output/Privacy/About trimmed to essentials. On: the Diagnostics section and advanced fields (credential source, upload encoder, realtime endpoint/model, network internals, capability scan detail, realtime smoke test, last-session detail) appear.

**6. Diagnostics reflect real values.**
Replace the hardcoded diagnostics with the persisted scan (`provider_capability`, `optimized_streaming_status` derived from capability + scan freshness), and either make `network_reachable` a real check or drop it; replace `last_session_status="none"` with a real last-session record or omit it. Anything that cannot be made real is removed rather than shown as a placeholder.

## Risks / Trade-offs

- [Realtime probe adds latency/cost to the scan] → It is a bounded silent-audio probe run only on explicit scan / onboarding / config change, never per session; it reuses the existing smoke-test machinery.
- [Stale capability after a provider-side change] → Mitigated by invalidating on endpoint/model/key change and an always-available manual re-scan; the WS→batch fallback still saves a session if a `realtime` verdict goes wrong later.
- [Removing the partial-transcript toggle is a behavior change] → Acceptable per explicit user direction ("preview follows endpoint, no detailed setting").
- [Large surface across engine/core/tauri/UI in one change] → Chosen deliberately (user wanted one change); tasks are grouped so backend capability/persistence lands before UI consumes it.
- [Spec overlap on `voice-input-ui` partial-preview wording] → This change expresses preview-follows-capability in `streaming-voice-input-performance`; the `voice-input-ui` "Batch-only recognition" scenario already covers the no-live-text case, so no `voice-input-ui` delta is needed.
