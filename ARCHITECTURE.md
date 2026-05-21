# Nyvox Architecture — Concept Background

> 實作真實來源為 OpenSpec：能力契約在 `openspec/specs/`，進行中與已歸檔的變更在 `openspec/changes/`。
> 本文件只提供高層次背景；若與 OpenSpec spec、design、tasks 衝突，一律以 OpenSpec 為準。

## Product direction

Nyvox 是 macOS 優先的系統級語音輸入工具。目標路徑是「按住/觸發熱鍵 → 錄音 → 辨識 → 後處理 → 把文字送到目前游標位置」。

MVP 以 OpenAI-compatible 雲端 STT 為主，先追求準確度、低延遲體感與端到端可用性。音訊會送到使用者設定的 endpoint，因此 UI、onboarding、HUD、diagnostics 必須清楚揭露 endpoint host 與資料流向。

本機辨識不是 MVP 核心賣點；只在 engine trait 層保留替換點，後續再接本機 backend。

## High-level shape

```text
Hotkey / UI command
      ↓
nyvox-core
  ├─ voice session state machine
  ├─ canonical audio segment types
  ├─ speech recognition engine trait
  ├─ upload encoder boundary
  ├─ text post-processing
  ├─ insertion adapter trait
  ├─ settings contracts
  └─ diagnostics contracts
      ↓
platform adapter
  ├─ nyvox-platform-macos (primary release target)
  └─ nyvox-platform-windows (in-progress adapter with compatibility gates)
      ↓
Tauri v2 shell + React/Vite UI
```

## Workspace boundaries

| Area | Purpose |
|---|---|
| `crates/nyvox-core` | Platform-neutral session, shared types, engine/post-processing/insertion/settings/diagnostics contracts. |
| `crates/nyvox-platform-macos` | macOS adapter boundary for permissions, CGEvent insertion, clipboard recovery, and Keychain work. |
| `crates/nyvox-platform-windows` | Windows adapter boundary for readiness, SendInput Unicode insertion, clipboard fallback recovery, and compatibility verification. |
| `crates/nyvox-engine-openai` | OpenAI-compatible backend boundary; HTTP/SSE implementation lands in later tasks. |
| `src-tauri` | Tauri v2 Rust shell. Owns two windows (`main` settings, `hud` overlay), HUD show/hide arbitration, and the session-event broadcast seam. |
| `ui` | React + Vite frontend with two entries: `index.html` (settings shell + onboarding wizard) and `hud.html` (floating HUD). |

## UI surface model

Nyvox runs **two windows**, not one combined GUI:

- **Settings window (`main`)** — a sidebar app (General / Recognition / Input / Output / Privacy / Diagnostics / About). Until first-run onboarding completes, a wizard takes over the window. Closing this window hides it; the background listener and HUD stay alive (Quit is the only way to terminate, via the app menu).
- **HUD window (`hud`)** — a borderless, transparent, always-on-top overlay that does not appear in the Dock/Alt-Tab and does not steal focus. It is hidden by default and shown only while a voice session needs feedback. Visibility is arbitrated in Rust (`dispatch_session_event` → show / hide-soon / hide-now), and content is driven by `session-event` Tauri events — there is no mock/preview surface and no demo session-event command.
- **macOS menu bar status item** — the stable background entry point while the settings window is hidden: Open Settings, Start at Login, Pause Listening, and Quit. Its labels are localized natively in Rust (the React catalog covers the windows). When the settings window is hidden, macOS switches to menu-bar-only presence (Dock icon hidden).

All user-facing windows are localized through a shared message catalog (`ui/src/i18n`) with English as the typed fallback and Traditional/Simplified Chinese, Japanese, and Spanish alongside it; the active locale follows the OS with a persisted manual override. Backend commands return stable codes that the UI localizes, so wording has a single source of truth.

The capture runtime that emits real session events is a later milestone; `dispatch_session_event` and the `cancel_active_session` / `retry_insertion` commands are the seams it will drive. A DEV-only fixture (`hud.html?debug=1`) exercises HUD visuals without that runtime.

## Design principles

- Core owns lifecycle and data contracts; UI renders state and sends commands.
- Recognition, upload encoding, post-processing, and insertion stay replaceable behind traits.
- macOS is default build target; Windows remains feature-gated until its milestone.
- MVP does not silently imply local/offline privacy. Remote-recognition disclosure is product-critical.
- Insertion failures must preserve final text so HUD can offer copy/retry recovery.

## Deferred areas

- Realtime WebSocket STT after MVP batch/SSE path.
- Local recognition backend behind existing engine trait.
- IMK, Windows TSF/SendInput, richer diagnostics, preview-first editor, full vocabulary UI.
