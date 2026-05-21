## Why

Two related CJK output-quality gaps live in `crates/nyvox-core/src/post_processing/mod.rs`, both about making dictated text read correctly **without rewriting the user's words**:

1. **Script faithfulness.** `simplified_to_traditional` is a hand-written 15-character table. It misses almost every real word (软件, 视频, 网络, 数据 …) and, being a naive 1-to-1 table, mishandles one-to-many cases (头发 → 頭發, not 頭髮).
2. **Spacing.** `format_mixed_chinese_english` only spaces CJK↔ASCII-alphanumeric, so half-width symbols against CJK are missed: `82%用到27號` → `82%用到 27 號` (no space after %).

Both live in the same module and the same `text-post-processing` capability, both add locale-defaulted Output settings, and both must touch the same `Voice input settings` requirement — so they are one change. Guiding principle: voice input is **faithful** — it normalizes character form, spacing, and punctuation form, but never substitutes the user's wording.

## What Changes

**Script normalization (faithful 繁/簡):**

- Replace the 15-character table with real OpenCC conversion via the pure-Rust `ferrous-opencc` crate (embedded dictionaries, no native dependency).
- Use `s2t` (Traditional) / `t2s` (Simplified) — character form + contextual disambiguation only. Explicitly **not** `s2twp` / `tw2sp`, which substitute regional vocabulary (軟件 must stay 軟件). Disambiguation: 头发→頭髮 vs 发现→發現.
- Add an **Output script** setting: Off / Traditional / Simplified, defaulted from the resolved locale.

**Spacing & punctuation:**

- Complete CJK↔half-width spacing (including symbols) by **porting AutoCorrect's spacing rules** (`autocorrect` is MIT; we reference its `src/rule` logic) implemented with the `regex` crate, which is already in the build tree via tauri — so this adds ~no binary weight. We do **not** depend on the `autocorrect` crate (its ~1.62 MB is mostly dead multi-filetype parser code we cannot strip). The `%` fix is one of its rules: `[0-9][%]` before CJK → `82%用到` → `82% 用到`. Port the WORD rules (letters, digits, %, ±numbers, +/#), the bracket rule, and the no-space-fullwidth cleanup; skip the code/math-oriented backtick/dollar/dash rules. Attribute AutoCorrect (MIT) in the source.
- Add a **Punctuation width** setting: Off (leave as-is) / Full-width. Full-width ports AutoCorrect's `fullwidth` rule — convert `, . : ! ?` to full-width only in CJK context, skip `;`, avoid URLs/decimals (Backbone.js, 3.14). No half-width direction.
- **Spellcheck/word-correction is dropped from this change** (it required the heavy `autocorrect` crate, is opt-in/off-by-default, and risks altering wording). It can be a separate future change.

**Both:**

- Converters/regexes built once per process (`OnceLock`), not per call. Conversion and formatting apply to the **final inserted transcript (final-only)**; the live partial preview is shown as-recognized and replaced by the formatted final in one update. Han-only — English, digits, punctuation, and non-Han scripts pass through. Keep the existing vocabulary and whitespace steps. Faithful: no enabled rule alters wording.
- Chinese-typography features default **on for Chinese locales, off otherwise** (ja/ko/en/es); Japanese has no strong Japanese↔Latin spacing convention, Korean word-spaces already and is not a Nyvox UI language.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-post-processing`: replace the always-on 15-char Simplified→Traditional table with faithful, user-selectable OpenCC `s2t`/`t2s` script normalization that disambiguates one-to-many mappings and never substitutes regional vocabulary; and complete CJK↔half-width spacing (fixing the `%` bug) with configurable, faithful full-width punctuation, via ported AutoCorrect rules.
- `voice-input-settings-shell`: add an Output script control and a grouped Chinese-text-formatting block (Auto spacing, Punctuation width), each with descriptions and locale-derived defaults.
- `voice-input-settings-diagnostics`: persist the output-script and two formatting preferences with locale-derived defaults and safe migration for older settings files.

## Impact

- `crates/nyvox-core/src/post_processing/mod.rs`: remove `simplified_to_traditional` and replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing`. Full step order: whitespace-normalize → vocabulary → spoken-punctuation → script conversion (OpenCC) → spacing (ported AutoCorrect rules) → punctuation-width. (Vocabulary stays before spoken-punctuation, matching current code.)
- Converters/compiled regexes as process-level `OnceLock` singletons; the per-call `BasicTextPostProcessor::default()` in `handle_final_text` (`src-tauri/src/capture.rs`, ~line 1099) must not rebuild dictionaries/regexes.
- `crates/nyvox-core/src/settings`: add `output_script` (Off / Traditional / Simplified), `auto_spacing` (bool), `punctuation_width` (Off / FullWidth); locale-derived defaults; safe parsing of older files. Serialization is hand-rolled (not serde-derived), so each field touches the struct, JSON write, JSON parse, and runtime-settings conversion. Defaults resolve the **concrete** active locale; when the stored locale is the `system` sentinel, resolve the OS locale first and default to Off/off when it is not Chinese.
- `crates/nyvox-core/src/post_processing` / `types`: extend `TextProfile` (currently only language + punctuation/vocabulary booleans) to carry the output-script and formatting preferences so they reach the processor.
- `ui` (Output settings + `ui/src/i18n`): Output script control + grouped formatting controls (Auto spacing, Punctuation width) with one-line descriptions, localized in all five UI languages.
- `Cargo.toml`: add `ferrous-opencc` (Apache-2.0) and `regex` (already in the workspace tree via tauri; MIT/Apache-2.0) to `nyvox-core`. Do **not** add `autocorrect`.
- Tooling: add a `cargo-deny` license audit (allow permissive, deny GPL/AGPL/LGPL) as a pre-ship gate, since the product may be closed-source commercial.
- Measured spike (stripped release): baseline 0.33 MB; +ferrous-opencc 2.54 MB (+2.2 MB, kept); +autocorrect crate would be 4.16 MB (+1.62 MB, rejected). Using already-present `regex` keeps the spacing addition near-zero.
- Tests (with real dictation samples): 軟件 stays 軟件 / 視頻 stays 視頻 (no →軟體/影片); 头发→頭髮, 发现→發現; 这个→這個; Simplified direction 這個→这个; `82%用到27號`→`82% 用到 27 號`; combined `这个用了82%`→`這個用了 82%`; code-prefix `%s`/`$1` not spaced; punctuation-width Off untouched / Full converts `,.:!?` → full-width in CJK context, skips `;`, leaves Backbone.js/3.14; non-Han + Japanese-kanji-when-Off untouched; non-Chinese locale unspaced by default; wording never changed.
- Non-goals: regional vocabulary substitution (`s2twp`/`tw2sp`); spellcheck/word-correction (dropped this change); deciding/inserting punctuation from pauses (recognition/LLM territory); Japanese/Korean script conversion or imposing Chinese formatting on them by default; spacing code/Markdown markup; fixing recognition mishearings; automatic/learned vocabulary or transcript logging.
