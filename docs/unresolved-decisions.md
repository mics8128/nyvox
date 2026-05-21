# Unresolved decisions and future milestones

These remain outside the MVP implementation source of truth for `build-efficient-voice-input`.

- VAD model: current MVP uses energy VAD; WebRTC and Silero remain benchmark candidates.
- macOS injection technique: CGEvent Unicode is MVP primary; pasteboard+restore is explicit fallback; AXUIElement direct insertion remains deferred.
- IMK strategy: keep behind a separate adapter milestone with official-doc verification, signing/install PoC, and per-app compatibility evidence.
- Windows compatibility: native `SendInput` Unicode insertion is the primary Windows AutoInsert path; future work should expand target compatibility evidence before considering any IME/TSF milestone again.
- Future local recognition backend: Whisper.cpp or another local engine remains behind `LocalRecognitionEngine`; not implemented in this change.
- Realtime recognition: WebSocket adapter exists behind capability/profile verification; remaining work is provider compatibility and latency hardening, not a reserved slot.
- Preview-first UX: reserved/disabled; no full preview editor in MVP.
- Debug retention UX: raw audio retention is off; any future retention requires explicit opt-in and disclosure.
- Vocabulary manager scope: MVP has vocabulary hook; full alias-management UI remains future.
- Advanced diagnostics scope: MVP exposes basic privacy-preserving cards; deeper developer diagnostics stay expandable/future.
