## 1. Reuse a warm HTTP client

- [ ] 1.1 Add a process-wide shared `reqwest::blocking::Client` (e.g. `OnceLock<Client>`) in `nyvox-engine-openai`; `OpenAiCompatibleEngine::new` clones the shared client instead of `Client::builder().build()`.
- [ ] 1.2 Move the timeout from the client builder to per-request `RequestBuilder::timeout(config.timeout)` on every recognition/transcription request (batch, SSE, multipart) so one client serves all configs.
- [ ] 1.3 Verify no API key/transcript/audio is cached or logged by the sharing change.

## 2. Proactive, cost-free realtime warming

- [ ] 2.1 Trigger `start_realtime_warm` proactively when realtime is the active path and prerequisites hold: at app startup, on warm-signature-affecting settings/credential change, and immediately after a warm session is consumed.
- [ ] 2.2 Refresh (re-warm) before the idle window and before the provider 60-min session limit; keep `clear_realtime_warm` on disclosure-off / signature change / network failure / realtime no longer active.
- [ ] 2.3 Assert warming appends/commits NO audio and creates no response while idle (cost-free); keep the `remote_disclosure_acknowledged` gate.

## 3. Pre-cache microphone device readiness

- [ ] 3.1 Resolve and cache the input device + stream config at startup and on device-change; press-time `open_input_stream` reuses the cache and only builds/plays the stream.
- [ ] 3.2 Do not open/hold the mic while idle (indicator stays off); fall back to live enumeration when the cached device is gone and refresh the cache.

## 4. Validation

- [ ] 4.1 Run `cargo test --workspace`, `cargo clippy --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`.
- [ ] 4.2 Manual onset check: cold vs warm realtime first-utterance latency; confirm second-utterance batch reuses the warm client.
- [ ] 4.3 Billing sanity check: hold a warm realtime session idle and confirm it produces no provider usage (no audio committed, no response created).
