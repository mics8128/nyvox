# Nyvox Roadmap — Concept Phases

> 實作真實來源為 OpenSpec：能力契約在 `openspec/specs/`，變更（進行中／已歸檔）在 `openspec/changes/`。
> 本文件只提供高層次背景與 phase ordering；具體 tasks、defaults、acceptance criteria 以 OpenSpec 為準。

## Phase 0 — Current change setup

- Establish Cargo workspace, Tauri v2 shell, React/Vite UI shell.
- Define core crate boundaries and shared contracts.
- Keep macOS as default target; keep Windows behind feature flag/stub boundaries.
- Rewrite architecture/roadmap to match cloud-STT MVP direction.

## Phase 1 — MVP: macOS + OpenAI-compatible STT

Goal: prove reliable one-shot voice input on macOS.

- Capture session lifecycle, hotkey modes, bounded buffers, VAD boundaries.
- OpenAI-compatible batch transcription with default WAV upload encoder.
- SSE partial transcript path where provider/model supports it; batch fallback otherwise.
- Traditional Chinese default post-processing and mixed zh/en formatting.
- macOS Accessibility/CGEvent insertion path with safe failure recovery.
- Tauri HUD, onboarding, settings, endpoint/API key setup, remote-recognition disclosure.
- Basic diagnostics for permissions, provider capability, upload encoder, timings, errors.

## Phase 2 — Realtime WebSocket recognition

Goal: reduce perceived latency beyond batch/SSE uploads.

- Add Realtime WebSocket adapter using PCM16 24 kHz chunks.
- Handle turn detection, partial ordering, reconnection, rate-limit state, cancellation.
- Keep same session/post-processing/insertion contracts.

## Phase 3 — Local recognition backend

Goal: add offline/local option without changing session behavior.

- Evaluate and implement local STT backend behind `SpeechRecognitionEngine`.
- Add model management, resource diagnostics, and local-vs-cloud settings.
- Update privacy disclosure so cloud and local modes are clearly distinct.

## Phase 4 — macOS desktop integration / Windows / advanced UI

Goal: deepen system integration after core path is proven.

- ✅ Delivered: macOS menu bar presence, Launch at Login, pause/resume, and editable hotkey setup (standard chords + bare right-side modifier activation; CapsLock dropped on macOS).
- ✅ Delivered: five-language UI (English, Traditional/Simplified Chinese, Japanese, Spanish) following the OS locale with a manual override, backend results returned as stable codes localized by the UI.
- macOS direct-insertion compatibility matrix and recovery diagnostics.
- macOS IMK milestone after verification and PoC.
- Windows SendInput compatibility gate first; TSF later if justified.
- Preview-first workflow, richer vocabulary manager, advanced diagnostics, debug retention UX.
- Broader app compatibility matrix and beta release hardening.

## Not committed yet

- Account system or cloud sync.
- Full cross-device vocabulary sync.
- Any claim that MVP runs fully offline.
