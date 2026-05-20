## 1. Capability scan (engine)

- [x] 1.1 Extend `probe_capabilities` (`crates/nyvox-engine-openai/src/lib.rs`) to attempt a bounded realtime WS open + append + commit after the batch/SSE checks, and set `realtime_supported` from the outcome (reuse the smoke-test machinery)
- [x] 1.2 Have the report classify the highest supported mode (`realtime` / `batch+sse` / `batch-only`)

## 2. Persistence (core + tauri)

- [x] 2.1 Add persisted fields to settings: detected capability + measured endpoint/model (+ timestamp), `developer_mode: bool` (default false), recognition `prompt: String`; remove the user-facing `partial_transcripts` and `language` profile from the surfaced set (keep `LanguagePreference` internal default for post-processing)
- [x] 2.2 Add a Tauri command that runs the unified scan and persists the result; invalidate/mark stale on endpoint/model/key change
- [x] 2.3 Add save commands for activation mode and recognition prompt; extend `UiSettings` with `developer_mode` and `prompt`

## 3. Runtime path selection (capture)

- [x] 3.1 In `begin_recording`, choose the path from the persisted capability: `realtime` → WS worker; `batch+sse`/`batch-only` → batch directly (skip the WS worker); unknown/stale → attempt realtime with the existing fallback
- [x] 3.2 Derive the engine partial-transcripts flag from the active path (realtime) instead of a stored preference

## 4. Diagnostics truth (tauri)

- [x] 4.1 Replace hardcoded `provider_capability` / `optimized_streaming_status` with the persisted scan result + freshness
- [x] 4.2 Make `network_reachable` a real check or remove it; replace `last_session_status="none"` with a real record or omit it; omit any field that cannot be made real

## 5. Settings & onboarding UI

- [x] 5.1 Add a developer-mode toggle (About/Advanced); gate the Diagnostics section and advanced fields behind it
- [x] 5.2 Recognition section/onboarding: add a Prompts field (placeholder pre-seeded with a language hint; sends exactly its content); remove the language-profile and partial-transcript displays; wire the unified capability-scan action (replacing the separate "test connection" / "realtime smoke" split for normal users; keep smoke detail under developer mode)
- [x] 5.3 Input section: make activation mode an editable control (push-to-talk / toggle)
- [x] 5.4 Trim Input/Output/Recognition of static implementation trivia (fixed capture limits, insertion internals, upload encoder, credential source) from the default view; move any that stay to developer mode
- [x] 5.5 Onboarding runs the capability scan at the recognition step and persists the result

## 6. Verify

- [x] 6.1 `cargo test` for affected crates passes (engine capability classification incl. realtime; settings persistence of new fields)
- [x] 6.2 `pnpm --dir ui build` passes; manual check via dev fixture / running app: developer mode hides/reveals correctly, Prompts field works, activation mode editable, scan persists and runtime honors it
