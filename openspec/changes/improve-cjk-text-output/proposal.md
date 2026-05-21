## Why

Two related CJK output-quality gaps live in `crates/nyvox-core/src/post_processing/mod.rs`, both about making dictated text read correctly **without rewriting the user's words**:

1. **Script faithfulness.** `simplified_to_traditional` is a hand-written 15-character table. It misses almost every real word (软件, 视频, 网络, 数据 …) and, being a naive 1-to-1 table, mishandles one-to-many cases (头发 → 頭發, not 頭髮).
2. **Spacing.** `format_mixed_chinese_english` only spaces CJK↔ASCII-alphanumeric, so half-width symbols against CJK are missed: `82%用到27號` → `82%用到 27 號` (no space after %).

Both live in the same module and the same `text-post-processing` capability, both add locale-defaulted Output settings, and both must touch the same `Voice input settings` requirement — so they are delivered as one change rather than two tightly-coupled, forcibly-sequential ones. The guiding principle for both: voice input is **faithful** — it normalizes character form, spacing, and punctuation/casing form, but never substitutes the user's wording.

## What Changes

**Script normalization (faithful 繁/簡):**

- Replace the 15-character table with real OpenCC conversion via the pure-Rust `ferrous-opencc` crate (embedded dictionaries, no native dependency).
- Use `s2t` (Traditional) / `t2s` (Simplified) — character form + contextual disambiguation only. Explicitly **not** `s2twp` / `tw2sp`, which substitute regional vocabulary (軟件 must stay 軟件, never 軟體). Disambiguation: 头发→頭髮 vs 发现→發現.
- Add an **Output script** setting: Off / Traditional / Simplified, defaulted from locale (zh-TW→Traditional, zh-CN→Simplified, otherwise Off).

**Spacing & formatting:**

- Complete CJK↔half-width spacing (including symbols) via the `autocorrect` crate (MIT, pangu-style), spacing rules only: `82%用到` → `82% 用到`, with the symbol staying attached to its number (`82%`).
- Add three Output settings: **Auto spacing** (on for zh, off otherwise), **Punctuation width** (Off / Full-width only — half-width is intentionally not offered: no native AutoCorrect support and no custom map this scope), **Word correction / spellcheck** (off, opt-in).
- Chinese-typography features default **off for non-Chinese locales** (ja/ko/en/es); Japanese has no strong Japanese↔Latin spacing convention, Korean word-spaces already and is not a Nyvox UI language.

**Both:**

- Converters loaded once per process (`OnceLock`), not per call. Conversion and formatting apply to the **final inserted transcript (final-only)**; the live partial preview is shown as-recognized and is replaced by the formatted final in one update. Han-only — English, digits, punctuation, and non-Han scripts pass through. Keep the existing vocabulary and whitespace steps. Faithful: no enabled rule alters wording.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-post-processing`: replace the always-on 15-char Simplified→Traditional table with faithful, user-selectable OpenCC `s2t`/`t2s` script normalization that disambiguates one-to-many mappings and never substitutes regional vocabulary; and complete CJK↔half-width spacing (fixing the `%` bug) with configurable, faithful punctuation-width and word-casing normalization.
- `voice-input-settings-shell`: add an Output script control and a grouped Chinese-text-formatting block (Auto spacing, Punctuation width, Word correction), each with descriptions and locale-derived defaults.
- `voice-input-settings-diagnostics`: persist the output-script and three formatting preferences with locale-derived defaults and safe migration for older settings files.

## Impact

- `crates/nyvox-core/src/post_processing/mod.rs`: remove `simplified_to_traditional` and replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing`. Full step order: whitespace-normalize → vocabulary → spoken-punctuation → script conversion (OpenCC) → spacing (AutoCorrect, spacing rules only) → punctuation-width → optional spellcheck. (Vocabulary stays before spoken-punctuation, matching current code.)
- Converters as process-level `OnceLock` singletons (per OpenCC direction); the per-call `BasicTextPostProcessor::default()` in `handle_final_text` (`src-tauri/src/capture.rs`, ~line 1099) must not reload dictionaries.
- `crates/nyvox-core/src/settings`: add `output_script` (Off / Traditional / Simplified), `auto_spacing` (bool), `punctuation_width` (Off / FullWidth), `spellcheck` (bool); locale-derived defaults; safe parsing of older files. Serialization is hand-rolled (not serde-derived), so each field touches the struct, JSON write, JSON parse, and runtime-settings conversion. Defaults resolve the **concrete** active locale; when the stored locale is the `system` sentinel, resolve the OS locale first and default to Off/off when it is not Chinese.
- `crates/nyvox-core/src/post_processing` / `types`: extend `TextProfile` (currently only language + punctuation/vocabulary booleans) to carry the output-script and formatting preferences so they reach the processor.
- `crates/nyvox-core` / `src-tauri/src/capture.rs`: pass the preferences into post-processing on realtime/batch/SSE.
- `ui` (Output settings + `ui/src/i18n`): Output script control + grouped formatting controls with one-line descriptions, localized in all five UI languages.
- `Cargo.toml`: add `ferrous-opencc` (Apache-2.0) and `autocorrect` (MIT).
- Tooling: add a `cargo-deny` license audit (allow permissive, deny GPL/AGPL/LGPL) as a pre-ship gate, since the product may be closed-source commercial.
- Tests (with real dictation samples): 軟件 stays 軟件 / 視頻 stays 視頻 (no →軟體/影片); 头发→頭髮, 发现→發現; 这个→這個; Simplified direction 這個→这个; `82%用到27號`→`82% 用到 27 號`; `25°C高`→`25°C 高`; punctuation-width Off untouched / Full converts ,.? → ，。？; spellcheck off leaves wording unchanged; non-Han + Japanese-kanji-when-Off untouched; non-Chinese locale unspaced by default; partial/final consistency; wording never changed.
- Non-goals: regional vocabulary substitution (`s2twp`/`tw2sp`); deciding/inserting punctuation from pauses or prosody (recognition model's or a future LLM-cleanup's job); Japanese/Korean script conversion or imposing Chinese formatting on them by default; spacing code/Markdown markup; fixing recognition mishearings (e.g. 語音→四云); automatic/learned vocabulary or transcript logging.
