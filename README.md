<div align="center">

# 🎙️ Nyvox

### Press a hotkey. Speak. Your words land at the cursor — in any app.

**The fast, private, no-compromise voice-to-text layer for your entire desktop.**

English · [繁體中文](./README.zh-TW.md) · [简体中文](./README.zh-CN.md) · [日本語](./README.ja.md) · [한국어](./README.ko.md) · [Español](./README.es.md)

![status](https://img.shields.io/badge/status-MVP-orange)
![platform](https://img.shields.io/badge/platform-macOS%20primary%20%7C%20Windows%20in%20progress-000000)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.85+-CE412B?logo=rust&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)
![license](https://img.shields.io/badge/license-MIT-green)

</div>

---

## What is Nyvox

Nyvox turns your voice into text **anywhere on your desktop**. Hold a hotkey, speak, and the recognized text is typed straight into whatever field your cursor is in — your editor, your browser, your chat app, your terminal. No window to switch to, no copy-paste dance.

It's **built CJK-first**: where most dictation tools treat Chinese/Japanese/Korean as an afterthought, Nyvox makes mixed Chinese-English (中英混打) dictation a first-class, *faithful* experience — and never rewrites the words you actually said.

Under the hood it's engineered like a serious tool, not a toy: a **Rust core** with a **Tauri + React** shell, where recognition, voice activity detection, text insertion, and settings are all swappable traits. Swap the recognition engine or add a new platform without touching the core.

- ⚡ **Instant** — streaming partials show as you talk; text lands the moment you stop.
- 🀄 **Faithful CJK / 中英混打** — automatic Traditional⇄Simplified normalization (character form only — 軟件 stays 軟件), clean spacing between Chinese and Latin/numbers (`82% 中文`), and optional full-width punctuation. It fixes spacing and script, never your wording.
- 🛟 **Never loses your words** — recognized text is *never* silently dropped. If insertion fails, the text is preserved with one-tap copy / retry.
- 🎯 **Inserts where you mean it** — direct keyboard-event insertion at the cursor; it never types into its own settings window.
- 🔒 **Private by default** — your API key lives in the macOS Keychain, you choose the recognition endpoint, and raw audio is discarded after recognition.
- 🌍 **Speaks your language** — the entire interface is localized in **English, 繁體中文, 简体中文, 日本語, 한국어, and Español**, following your system language with a manual override.
- 🪶 **Stays out of the way** — a floating HUD appears only during a voice session; otherwise Nyvox lives quietly in the menu bar.

## Built for CJK · 中英混打

This is the wedge. English-prose dictation tools handle code-switching poorly: they drop the space between 中文 and English, leave half-width punctuation in Chinese sentences, or "helpfully" swap your vocabulary for a regional variant. Nyvox treats faithful CJK output as a first-class job:

- **Faithful Traditional ⇄ Simplified** — character-form normalization with proper disambiguation (头发 → 頭髮 vs 发现 → 發現), powered by OpenCC. It changes the *script*, never the *word*: say 軟件 and you get 軟件, even in Traditional mode — Nyvox never substitutes 軟體/視頻→影片 behind your back.
- **CJK ↔ Latin spacing** — the space you'd type by hand is inserted automatically: `用了 GPT 之後`, `82% 中文`, `C++ 很快`.
- **Full-width punctuation (optional)** — convert `,。?` to their full-width forms in Chinese context only, leaving `3.14`, `12:30`, and `Backbone.js` alone.
- **Output script as a setting** — Off / Traditional / Simplified, defaulted per UI locale; independent of the recognition language.
- **CJK-first, not Chinese-only** — Chinese ships these built-in rules today; Japanese and Korean are first-class UI/recognition locales that **pass through** untouched (no guessed script/spacing/honorific rewrites) until native-reviewed rules are added.

> Core principle: **voice input is faithful.** Nyvox fixes spacing, script form, and punctuation width — it never silently rewrites the words you spoke.

## How it works

```mermaid
flowchart LR
    HK([Global hotkey]) --> CAP[Mic capture<br/>cpal · VAD]
    CAP --> ENG[OpenAI-compatible<br/>recognition engine<br/>SSE streaming / batch]
    ENG --> POST[Post-processing<br/>punctuation · language]
    POST --> OUT{Output}
    OUT -->|auto-insert primary| CG[CGEvent / native input<br/>insert at cursor]
    OUT -->|explicit recovery| CB[copy / retry paste<br/>clipboard recovery]
    CAP -. level/state .-> HUD[[Floating HUD]]
    ENG -. partial .-> HUD
```

## Highlights

| | |
|---|---|
| 🧩 **Modular core** | Recognition engine, VAD, text insertion, and settings storage are all swappable traits; platform-agnostic logic lives in `nyvox-core`. |
| 🔌 **Pluggable recognition** | MVP uses OpenAI-compatible cloud recognition (SSE streaming, auto-fallback to batch when SSE is weak); on-device recognition (Whisper.cpp, etc.) is a planned track. |
| ⌨️ **Flexible hotkeys** | Standard chords everywhere; on macOS you can also use a bare **right Command / right Option / right Control** as a push-to-talk key. Capture-time validation blocks unsafe or typo-prone bindings. |
| 🖥️ **Platform adapters** | macOS uses Accessibility / CGEvent direct insertion; Windows uses the SendInput Unicode path (in progress). |
| 🛡️ **Fail-safe** | Secure Input detection and insertion failure preserve your text and route to a HUD recovery card (copy / ⌘V retry with clipboard save-restore isolation). |
| 🪟 **Floating HUD** | A borderless, always-on-top window that appears only during a session, showing live audio level and recognized text. |
| 🀄 **Faithful CJK output** | OpenCC Traditional⇄Simplified (form only, never wording), CJK↔Latin auto-spacing, and optional Chinese-context full-width punctuation — the 中英混打 wedge most dictation tools miss. |
| 🌍 **Six-language UI** | English, Traditional Chinese, Simplified Chinese, Japanese, Korean, and Spanish — including the menu-bar item — following the OS locale with a manual override. |
| 🧭 **Guided permissions** | Interactive onboarding triggers the system prompt, adds Nyvox to the list, and deep-links to the right privacy pane. |

## Architecture

```
nyvox/
├── crates/
│   ├── nyvox-core/            # Platform-agnostic core: audio, VAD, engine trait, insertion, session, settings, post-processing
│   ├── nyvox-engine-openai/   # OpenAI-compatible recognition engine (SSE streaming + batch fallback)
│   └── nyvox-platform-macos/  # macOS adapter: CGEvent insertion, permission probe/request, clipboard isolation, microphone
├── src-tauri/                 # Tauri shell: IPC commands, capture runtime, HUD lifecycle, global hotkey, menu bar
├── ui/                        # React 19 frontend: floating HUD + sidebar settings + onboarding wizard + i18n catalog
└── openspec/                  # Spec-driven source of truth: capability contracts and changes
```

**Stack:** Rust 1.85 · Tauri 2 · React 19 · TypeScript · Vite · cpal (audio) · reqwest (HTTP/SSE)

## Getting started

### Requirements

- macOS (Apple Silicon or Intel) + Xcode Command Line Tools
- Rust ≥ 1.85 · Node ≥ 20 (24 recommended) · pnpm ≥ 10
- **CMake** (build machine only) — builds the vendored, statically-linked libopus used for Ogg/Opus upload encoding. End users install nothing; the codec is linked into the app. (`brew install cmake`)

### Install and run

```bash
pnpm install          # install @tauri-apps/cli and frontend deps (workspace)
pnpm tauri dev        # launch Nyvox (frontend HMR + Rust auto-rebuild)
```

### Package

```bash
pnpm package:mac      # Apple Silicon DMG on macOS
pnpm package:windows  # NSIS setup EXE on Windows
```

See [Packaging Nyvox](./docs/packaging.md) for CI artifacts, output paths, and signing notes.

### Verify

```bash
cargo test --workspace        # Rust tests
cargo clippy --workspace      # lint (should be warning-free)
pnpm --dir ui build           # frontend type-check + build
openspec validate --strict    # spec contract validation
```

## macOS permissions

| Permission | Purpose | Required |
|------------|---------|----------|
| **Microphone** | Capture your voice | Required |
| **Accessibility** | Insert text into the active app via CGEvent | Required for auto-insert (not for clipboard-only) |
| **Input Monitoring** | Low-level hotkeys (e.g. bare right-modifier activation) | Only for low-level bindings |

The in-app onboarding guides you through granting these: the button triggers the system prompt **and adds Nyvox to the list** — just flip the switch (no drag-and-drop on modern macOS).

> **Dev tip:** `tauri dev` runs an ad-hoc-signed binary, so the Accessibility grant resets on every rebuild. The easiest fix is to add your **terminal** to Accessibility and launch `pnpm tauri dev` from it (the child process inherits the terminal's stable grant). Nyvox's normal behavior is auto-insert first; the clipboard is only an explicit copy/retry recovery.

## Privacy

- Your API key is stored in the **macOS Keychain** (release) / a local file (dev), never in plain settings.
- Audio is sent to the OpenAI-compatible endpoint **you configure**; the UI shows a sanitized endpoint host throughout.
- Raw audio is **not** retained by default; diagnostics never contain raw audio, the API key, or target-app content.

## Project status

The MVP core path (hotkey → record → streaming recognition → insert at cursor) targets **macOS** as the primary release platform; Windows has partial adapter/runtime support but still needs a compatibility gate. **Non-goals (this phase):** InputMethodKit, on-device recognition, preview-first editing, multi-segment insertion.

## Spec-driven development

The source of truth for behavior is `openspec/`. Every capability has a behavior contract (spec), and every change follows proposal → design → tasks → specs delta, archived to `openspec/specs/` after merge.

## Documentation

- [Architecture](./ARCHITECTURE.md)
- [Roadmap](./ROADMAP.md)
- [OpenSpec capability contracts & changes](./openspec/)

## License

[MIT](./Cargo.toml)
