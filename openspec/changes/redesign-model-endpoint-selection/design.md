## Context

Recognition setup today is free-text endpoint + free-text model + a manual capability scan whose verdict is an opaque code. The runtime picks the path from a persisted `DetectedCapability` (`Unknown|BatchOnly|BatchSse|Realtime`) ladder. Two structural assumptions in that design are false, verified against the live OpenAI endpoint on 2026-05-21 with a natural TTS speech sample (curl for batch/SSE; a throwaway WS spike for realtime, streaming a paused two-sentence clip and timing the deltas):

Path support and batch latency:

| Model | batch REST | SSE (`stream=true`) | realtime WS | batch latency |
|---|:---:|:---:|:---:|---|
| gpt-4o-mini-transcribe | ✓ | ✓ | ✓ | 0.9s |
| gpt-4o-transcribe | ✓ | ✓ | ✓ | 1.4s |
| whisper-1 | ✓ | ✗ (stream=true silently ignored → full json) | ✓ | 1.7s |
| gpt-realtime-whisper | ✗ 404 | ✗ 404 | ✓ | n/a (realtime-only) |

Realtime streaming behaviour is flipped by `turn_detection` (deltas arriving *during* speech):

| Model | vad=none (manual commit) | server_vad / semantic_vad |
|---|---|---|
| gpt-4o-transcribe / mini | batch-like (deltas only after commit) | live, token-level, segments at pauses |
| whisper-1 | whole utterance at end | live, but each segment arrives whole |
| gpt-realtime-whisper | live, continuous token-level (first delta ~1.4s) | 0 transcript (broken) |

So: (1) "WS accepts a session" ≠ "it streams live", which is exactly what the current probe assumes; and (2) one `model` string cannot serve both batch and realtime when realtime-only models exist (`gpt-realtime-whisper` 404s on batch, breaking the WS→batch fallback). All three transcription models also return Simplified Chinese under `language=zh`.

## Goals / Non-Goals

**Goals:**
- The happy path requires the user to provide only an API key; everything else is defaulted or auto-detected.
- Picking a model is picking an experience (speed + streaming tier visible at selection time).
- Detection is correct (verifies real streaming) and cheap (zero probe for known models, including through a custom proxy).
- When more than one good path exists, the user can choose, but never has to.
- Realtime-only models never silently lose their fallback.

**Non-Goals:**
- A full multi-provider catalog. v1 is OpenAI-implicit with a custom-endpoint escape hatch (Groq/Azure/local are later).
- Measuring transcription *accuracy* automatically (no ground-truth harness); the catalog's quality hints are curated.
- Changing the capture/insertion runtime beyond path/shape selection.

## Decisions

### D1 — Built-in catalog + hybrid `/v1/models` discovery
Ship a static catalog of known OpenAI models carrying measured truth (paths, realtime session shape, batch-fallback flag, speed/quality hints). The model dropdown is the intersection of the endpoint's live `GET /v1/models` and the catalog (so it reflects what the account can actually use), with catalog metadata for labels. Unknown ids from `/v1/models` remain selectable as plain entries; a free-text field covers endpoints without `/v1/models`.
- *Alternatives:* pure hardcoded catalog (goes stale, can't see account access); pure live fetch (no streaming-tier metadata, not every gateway implements `/v1/models`). Hybrid gets both.

### D2 — Two-layer capability resolution
Resolve capability by **identity first, behaviour second**:
1. If the model id matches the catalog → use the catalog's paths + session shape. Zero network probe. This holds through a custom proxy because behaviour follows the model id, not the host.
2. If the id is unknown → run the behavioural probe (D3).
- *Rationale:* makes the common case (OpenAI's four models, even via `llm-center`) instant and free; reserves probing for genuinely novel models.

### D3 — Probe criterion = real incremental streaming + session-shape discovery
The behavioural probe (unknown models only) must:
- `GET /v1/models` — auth + reachability + existence;
- batch `POST` — 200 vs 404 (realtime-only detection);
- `stream=true` — require `text/event-stream` *and* real delta events (whisper-1's silent-ignore must classify as no-SSE);
- realtime WS — stream a short **paused** test clip, try candidate session shapes (continuous-no-VAD and server-VAD), and accept realtime only when transcript **deltas arrive during the clip**; record which shape streamed.
Replaces the current "any WS event ⇒ realtime ✓".
- *Alternatives:* keep the lenient check (wrong, as measured); require a human to confirm (defeats "minimal setup").

### D4 — Endpoint profile data model
Persist a profile, not a single enum verdict:
```
EndpointProfile {
  batch_supported, sse_supported, realtime_supported : bool,
  realtime_shape : Continuous | ServerVad | None,
  has_batch_fallback : bool,
  measured_endpoint, measured_model : String,   // staleness key (extends today's capability_endpoint/model)
}
```
The runtime needs `realtime_shape` to open the session correctly; it is not derivable from a 4-value enum. Staleness reuses today's `fresh_capability()` pattern (invalidate when endpoint/model changes).
- *Alternatives:* keep `DetectedCapability` enum (cannot express realtime-only-without-batch, nor the session shape).

### D5 — Dual model roles
Separate the realtime/primary model from the batch-fallback model. For catalog models with a batch path, fallback = the same model. For realtime-only models (`gpt-realtime-whisper`), `fallback_model` is a distinct, user-visible choice (default `gpt-4o-mini-transcribe`). This is the user's chosen "偵測到 realtime-only 時提供備援選項".
- *Alternatives:* one model field (today) — silently breaks fallback; forbid realtime-only models (removes a genuinely best-for-some option).

### D6 — Path selection = profile ∩ preference, default robust
The runtime path is chosen from the profile and a persisted user preference:
- The preference UI is shown only when the profile proves **more than one** path streams well; its options contain only proven paths.
- Framed as experience, not jargon: `穩定優先` → batch+SSE; `即時優先` → realtime (applied with the profile's session shape).
- Default = `穩定優先` (batch+SSE): one clean final, fast, has fallback, no segment stitching. Measured rationale: for short push-to-talk utterances, gpt-4o realtime+VAD only reveals text at pauses (segmented) — little live benefit over SSE, with stitching/mis-segmentation cost. Continuous live preview is the reason to opt into realtime, and is best on `gpt-realtime-whisper`.

### D7 — Reactive validation, not a button
Entering/blurring the API key (and changing endpoint/model) triggers a debounced `GET /v1/models` that doubles as auth + reachability check and model discovery, surfaced as a live status pill and a plain-language result (`✓ 已連線 · 穩定模式可用` / `✗ 金鑰無效`). No "save then scan". A manual "重新偵測" remains for the unknown-model probe.

### D8 — Custom endpoint is a lightweight toggle
A single `OpenAI(預設) / 自訂端點` toggle (not a provider catalog) reveals the endpoint URL + optional key (local proxies may need none). Behaviour resolution still runs (D2/D3); known model ids served through the proxy stay on the catalog fast path.

### D9 — Traditional-Chinese prompt default
Seed the recognition prompt with a Traditional-Chinese hint by default (clearable). Measured: `language=zh` yields Simplified across all three transcription models. The existing `text-post-processing` Traditional profile remains the second line of defence.

### D10 — Realtime session opened by shape
`capture.rs`/the realtime options carry the session shape from the profile: `Continuous` (manual commit, no VAD) for `gpt-realtime-whisper`; `ServerVad` for gpt-4o/whisper-1 realtime. The engine's existing `REALTIME_SESSION_SHAPES` becomes profile-driven instead of try-all-each-session.

## Risks / Trade-offs

- **Catalog drifts as OpenAI renames/adds models.** → Hybrid discovery (D1) means a stale catalog never blocks: unknown ids fall to free-text + the behavioural probe; catalog only enriches labels.
- **Custom proxy with non-OpenAI URL conventions (esp. realtime path).** → batch/SSE detect reliably; realtime may false-negative to SSE (still functional). Provide a developer-mode manual capability/shape override as the escape hatch.
- **Behavioural probe sends a short audio clip + opens a WS (cost/latency).** → Runs once per unknown config, persisted; never on the catalog fast path.
- **VAD segmentation (斷句) on the realtime path.** → Only reached when the user opts into `即時優先`; the runtime must stitch multi-segment finals, and `穩定優先` (default) avoids it entirely.
- **`/v1/models` doesn't distinguish transcription vs realtime models.** → Cross-reference with catalog name patterns; unknowns are still selectable and resolved by probe.

## Migration Plan

- Settings file is forward-compatible: new fields (`realtime_shape`, `has_batch_fallback`, `fallback_model`, path preference) parse with defaults when absent, mirroring how `detected_capability`/`capability_*` were added. Existing `endpoint_base_url`/`model` are retained; `capability_endpoint`/`capability_model` generalize into the profile's `measured_*`.
- On first load of an older settings file, capability is treated as stale (`Unknown`) and re-resolved via D2 on next connect — no manual user action.
- Remove `backend` and the partial-transcript user toggle from the surfaced set (keep internal defaults), consistent with the prior settings-rework direction.
- No rollback hazard: detection is read-only against the provider; worst case falls back to free-text + probe.

## Open Questions

- Should `即時優先` be offered at all for gpt-4o (segmented, marginal benefit for short utterances), or reserved for `gpt-realtime-whisper` continuous? Leaning: offer it but default off, and label the segmented behaviour.
- Default `fallback_model` for realtime-only selections — `gpt-4o-mini-transcribe` (fastest) assumed; confirm during apply.
- Whether to also fetch per-model pricing/quality from any API or keep curated hints (currently curated).
