## Context

Recognition onset has three avoidable costs today:
- `OpenAiCompatibleEngine::new` (`crates/nyvox-engine-openai/src/lib.rs:537`) builds a fresh `reqwest::blocking::Client` per recognition; the engine is constructed per `run_recognition` / `run_realtime_recognition` / `start_realtime_warm`, so each pays DNS + TLS + cold pool.
- The realtime warm machinery (`RealtimeWarmState`, `start_realtime_warm`, `take_warmed_realtime_session` in `src-tauri/src/lib.rs`) is complete but only invoked from the realtime streaming test, with `REALTIME_WARM_IDLE_TIMEOUT = 45s` and no re-warm after consumption.
- The cpal input device is enumerated and configured in `open_input_stream` at press time (`src-tauri/src/capture.rs`).

Billing is verified: idle Realtime WebSocket sessions are free; cost accrues only on committed audio / created Responses. Warming therefore must never append audio while idle.

## Goals / Non-Goals

**Goals:** lower second-and-subsequent-utterance onset via a warm HTTP client; make the realtime first utterance usually warm at zero cost; shave device-setup time off capture onset. Keep all existing fallbacks, the disclosure gate, and privacy posture.

**Non-Goals:** holding the microphone open while idle; sending any audio while idle; changing recognition semantics or adding STT features; non-macOS-specific device pre-warm.

## Decisions

1. **Process-wide shared `reqwest::blocking::Client`.**
   Build one client lazily (e.g. `OnceLock<Client>`) in the engine crate and clone it into each `OpenAiCompatibleEngine` (reqwest `Client` is `Arc`-backed; cloning shares the pool). Move the timeout from `Client::builder().timeout()` to per-request `RequestBuilder::timeout(config.timeout)` so one client serves every endpoint/timeout. This keeps the connection pool, DNS cache, and TLS sessions warm across utterances.

   Alternative considered: cache engines keyed by config. Rejected — the client (pool/DNS/TLS) is the expensive part and is config-independent; sharing just the client is simpler and covers it.

2. **Proactive, sustained, cost-free-while-idle realtime warming.**
   Tighten `realtime_warming_enabled` to gate on BOTH `remote_disclosure_acknowledged` AND "realtime is the active path" (the persisted profile proves realtime and the user preference selects it, i.e. the next session would actually open realtime) — today it checks disclosure only. Trigger `start_realtime_warm` at: app startup (when those hold), settings/credential changes that change the warm signature or the active path, and immediately after a warm session is consumed. Refresh before the idle window and before the provider's 60-min session cap. Warming only opens the session + sends `session.update`; it **never appends/commits audio**, so no audio duration is processed.

   Billing nuance (transcription sessions are billed by audio duration, not connection time; bandwidth/connections are free): zero-idle-cost is strongly indicated but not explicitly documented for the idle transcription case, so it is treated as a verify-then-rely item (see tasks). On any signature/active-path change, disclosure-off, or network failure, close and clear (existing `clear_realtime_warm`).

   Alternative considered: warm regardless of path preference. Rejected — only warm when realtime is actually the path that will be used, to avoid pointless connections (and any duration billing if a warm session were ever fed audio).

3. **Pre-cache device readiness, do not hold the mic open.**
   At startup, resolve the default input device + chosen stream config and cache them, so press-time `open_input_stream` skips enumeration/negotiation and only builds+plays the stream. The mic is opened only at press time (no continuous capture, mic indicator stays off while idle).

   Invalidation mechanism (Codex flagged there is no current device-change hook): there is no cpal device-change event on macOS, so use a **cheap press-time validation** — compare the cached device's id/name against the current default input device; if it differs or the device is gone, re-enumerate and refresh the cache for that session. Optionally (enhancement) register a CoreAudio property listener on `kAudioHardwarePropertyDefaultInputDevice` via small FFI to refresh proactively, but the press-time check is the baseline and is sufficient for correctness.

   Alternative considered: open and hold a muted stream. Rejected — lights the mic indicator and conflicts with the privacy posture for marginal extra savings.

## Risks / Trade-offs

- Shared client + per-request timeout must preserve current timeout behavior; verify long batch uploads still honor `config.timeout`.
- A warm session can be invalidated server-side (expiry/network); consumption must still gracefully fall back to a cold open (existing "cold connection during short utterance" handling covers this).
- Cached device can become stale (unplugged); must detect device-change and re-enumerate, else press-time fails — keep a live-enumeration fallback.
- Sustained warming holds one idle WS while realtime is active; free per billing, but close it when realtime is no longer the active path or disclosure is revoked.

## Migration Plan

1. Shared HTTP client + per-request timeouts; run recognition tests.
2. Wire proactive/sustained warming triggers; assert no audio is sent while idle.
3. Device-readiness cache + invalidation.
4. Validate: `cargo test --workspace`, `cargo clippy`, `pnpm --dir ui build`, `openspec validate --all --strict`; manual onset check (cold vs warm) and a billing sanity check (idle warm session produces no usage).

Rollback: revert to per-engine client / one-shot warming / press-time enumeration independently; each decision is isolated.

## Open Questions

- Should warming also cover the non-realtime (SSE) path by pre-opening a pooled connection via a cheap HEAD/keep-alive ping? (Leaning no for v1; the shared client already keeps the pool warm after the first request.)
