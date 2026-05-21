## Why

Nyvox currently "converts" Simplified to Traditional with a hand-written 15-character table (`simplified_to_traditional` in `crates/nyvox-core/src/post_processing/mod.rs`). It misses almost every real word (软件, 视频, 网络, 数据 …), and because it is a naive 1-to-1 table it gets one-to-many cases wrong (头发 would become 頭發, not 頭髮).

Voice dictation must be faithful: it should output the words the user actually spoke. So the fix is a real, dictionary-based **character-form** conversion that (a) correctly disambiguates one-to-many Simplified→Traditional mappings, and (b) **never substitutes regional vocabulary** — if the user says 軟件, it stays 軟件 even in Traditional mode. This deliberately uses OpenCC `s2t` / `t2s` (character + contextual disambiguation) and explicitly **not** `s2twp` / `tw2sp`, which would rewrite the user's wording (e.g. 軟件→軟體, 視頻→影片).

The conversion direction is an **output** concern, independent of the recognition language (繁/簡 is invisible to the model — both are `zh`). It is exposed as a small, user-controlled setting (Off / Traditional / Simplified) defaulted from the UI locale. It is deterministic, with no logging, no learned personalization, and no transcript storage — consistent with Nyvox's privacy posture.

## What Changes

- Replace the 15-character `simplified_to_traditional` table with real OpenCC-class conversion via the pure-Rust `ferrous-opencc` crate (dictionaries embedded in the binary; no native C++ dependency, nothing extra to ship).
- Use `s2t` for Traditional and `t2s` for Simplified — character form + contextual disambiguation only. Do **not** use `s2twp` / `tw2sp`; regional vocabulary is never substituted, so the user's exact wording is preserved.
- Add a single user-facing **Output script** setting with three options (Off / Traditional / Simplified), each with a one-line description, in the Output section. Default derived from locale (zh-TW→Traditional, zh-CN→Simplified, otherwise Off).
- Conversion affects only Han characters; English, numbers, punctuation, and non-Han scripts (Japanese kana, Hangul) pass through unchanged. Japanese/other locales default to Off so Japanese kanji are not corrupted.
- Apply deterministically to both partial and final transcripts (fixed behavior, not a separate setting).
- Load the converter **once per process** (e.g. `OnceLock`) rather than per transcription, since the current call-site builds a post-processor per final-text call.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-post-processing`: replace the always-on Simplified→Traditional profile with a faithful, user-selectable output script normalization (Off / Traditional / Simplified) that disambiguates one-to-many mappings and never substitutes regional vocabulary.
- `voice-input-settings-shell`: add a user-facing Output script control (Off / Traditional / Simplified) with per-option descriptions, defaulted from the active locale.
- `voice-input-settings-diagnostics`: persist the output script preference with a locale-derived default and safe migration for older settings files.

## Impact

- `crates/nyvox-core/src/post_processing/mod.rs`: remove `simplified_to_traditional` (15-char table); route conversion through a `ferrous-opencc`-backed converter selected by the output-script preference; keep whitespace, mixed-CJK spacing, punctuation cleanup, vocabulary, and spoken-punctuation steps unchanged.
- Converter lifecycle: a process-level singleton (`OnceLock`) per direction, loaded on first use (dictionaries are embedded in the binary).
- `crates/nyvox-core/src/settings`: add an `output_script` field (enum Off / Traditional / Simplified) with a locale-derived default and safe parsing of older files.
- `crates/nyvox-core` / `src-tauri/src/capture.rs`: pass the output-script preference into post-processing on every path (realtime / batch / SSE); the per-call `BasicTextPostProcessor::default()` at `capture.rs:991` must not reload dictionaries.
- `ui` (Output settings + `ui/src/i18n`): a 3-option control with one-line descriptions, localized in all five UI languages.
- `Cargo.toml`: add `ferrous-opencc` (Apache-2.0, pure Rust, embedded dicts; ~+1–2 MB binary).
- Tests: disambiguation (头发→頭髮, 发现→發現), faithfulness (軟件 stays 軟件; 視頻 stays 視頻; never →軟體 / 影片), Simplified direction (這個→这个), non-Han untouched, Japanese kanji untouched when Off, partial/final consistency.
- Non-goals: regional vocabulary substitution (`s2twp` / `tw2sp`), Japanese/other-language script conversion, automatic/learned vocabulary, transcript logging, recognition prompt steering, pause-aware spacing (separate change), LLM cleanup.
