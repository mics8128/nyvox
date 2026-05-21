## Context

Recognized text is normalized in `crates/nyvox-core/src/post_processing/mod.rs` (`BasicTextPostProcessor`). Today it runs a 15-char `simplified_to_traditional` table and a `format_mixed_chinese_english` spacing pass that only handles CJK↔ASCII-alphanumeric. `nyvox-core` currently has **zero external dependencies**. The realtime path post-processes joined segments via `BasicTextPostProcessor::default().process_final(...)` in `handle_final_text` (`src-tauri/src/capture.rs`, ~line 1099), building a fresh processor per call. `LanguagePreference` is only `TraditionalChinese` / `English` / `MixedTraditionalChineseEnglish` / `Auto`; recognition sends `zh`/`en`/none, so 繁/簡 and typography are output concerns. UI locales: en / zh-TW / zh-CN / ja / es (no Korean).

This change merges what were two tightly-coupled changes (script conversion + symbol spacing).

## Goals / Non-Goals

**Goals:** faithful 繁/簡 character-form conversion with one-to-many disambiguation (Off/Traditional/Simplified); complete, faithful CJK↔half-width spacing (fix the `%` bug); user-selectable full-width punctuation; locale-derived defaults; deterministic; privacy-clean; lean binary.

**Non-Goals:** regional vocabulary substitution (`s2twp`/`tw2sp`); spellcheck/word-correction (dropped this change — required the heavy `autocorrect` crate, off-by-default, alters wording); deciding/inserting punctuation from pauses; Japanese/Korean script conversion or imposing Chinese typography by default; spacing code/Markdown; recognition mishearings; learned personalization or logging.

## Decisions

1. **Faithful conversion: `s2t`/`t2s`, never `s2twp`/`tw2sp`.** ST/TS phrase dicts do disambiguation (same word — 头发→頭髮); TW dicts do regional substitution (different word — 軟件→軟體). Use only the former.

2. **OpenCC crate: `ferrous-opencc`** (pure Rust, FST, dicts embedded, supports `s2t`/`t2s`, Apache-2.0). Measured +2.2 MB (kept — it is the core feature).

3. **Spacing & punctuation: port AutoCorrect's rules, do NOT depend on the crate.** Spike showed `autocorrect` adds +1.62 MB, ~0.87 MB of which is dead multi-filetype parser code with no feature flag to strip. Instead, port its `src/rule` logic (MIT — attribute Jason Lee) implemented with the `regex` crate, which is **already in the build tree via tauri** (`regex v1.12.3`), so the spacing/punctuation addition is near-zero binary. Port: the WORD strategeries (CJK↔letters/digits incl. the `[0-9][%]` rule, ±numbers, +/#; with the `%`/`$`/`\` code-prefix guard), the bracket rule, the no-space-fullwidth cleanup, and the `fullwidth.rs` punctuation rule. Skip the code/math-oriented backtick/dollar/dash rules. CJK class follows AutoCorrect: `\p{Han}|\p{Hangul}|\p{Katakana}|\p{Hiragana}|\p{Bopomofo}` for spacing; full-width uses `\p{CJ}` (no Hangul).

4. **Output script and typography are output axes, independent of `LanguagePreference`**, driven by an extended `TextProfile`; defaults from the concrete active locale. Resolve a `system` locale sentinel to the OS locale first; default Off/off when not Chinese.

5. **Punctuation width = two options: leave-as-is / full-width.** Full ports `fullwidth.rs`: convert `, . : ! ?` to full-width only in CJK context, skip `;` (deliberately, like AutoCorrect), avoid URLs/decimals (Backbone.js, 3.14). No half-width direction. Default leave-as-is (faithful).

6. **Chinese-typography features default on for Chinese locales, off otherwise** (ja/ko/en/es). For pure en/es spacing is a no-op anyway; Japanese convention is weak and punctuation differs.

7. **OnceLock singletons**, loaded once: the OpenCC converters (per direction) and the compiled regexes. The per-call processor at `capture.rs:~1099` must not rebuild them.

8. **Post-processing order (final-only):** whitespace-normalize → vocabulary → spoken-punctuation → script conversion → spacing → punctuation-width, applied to the final inserted transcript. The live partial preview is shown as-recognized and replaced by the formatted final in one update (avoids phrase-level OpenCC revising displayed partial text). Han-only; non-Han passes through.

9. **Faithfulness invariant:** no enabled rule changes the user's wording — only character form, spacing, and punctuation form.

## Risks / Trade-offs

- **Binary size — measured.** baseline 0.33 MB → +ferrous 2.54 MB → +autocorrect crate 4.16 MB. We keep ferrous (+2.2 MB) and reuse the already-present `regex` (≈ free), avoiding the +1.62 MB `autocorrect` crate.
- **Porting fidelity:** the ported rules must match AutoCorrect's behavior on edge cases (code prefixes `%s`/`$1`, URLs, decimals, `;`). Cover with tests mirroring AutoCorrect's own test cases.
- **`regex` runtime presence:** it is a transitive runtime dep via tauri-utils; confirm during impl it is linked into the final binary (high confidence).
- **`ferrous-opencc` young/single-maintainer** — pin version; Apache-2.0, vendored dicts, forkable.
- **OpenCC already-Traditional input** for `t2s` — confirm behavior on mixed input.

## Migration Plan

1. Add `ferrous-opencc` + `regex` to `nyvox-core`; build the OpenCC converter (OnceLock per direction) and the ported spacing/punctuation rules (OnceLock-compiled regexes; attribute AutoCorrect MIT).
2. Replace `simplified_to_traditional` and the spacing/cleanup passes; wire the preferences in the defined order.
3. Add settings fields + locale defaults (with `system` resolution) + safe older-file parsing; extend `TextProfile`.
4. Add Output UI (script control + Auto spacing + Punctuation width) + i18n.
5. Add `cargo-deny` license gate; add tests; run `openspec validate --strict`.

Rollback: default Output script Off, Auto spacing off, Punctuation width Off (text passes through), or revert the patch.

## Open Questions

- Confirm `regex` is linked into the final release binary (not build-only) — measure the real app delta during impl.
- Confirm `t2s` behavior for the Simplified direction on already-Traditional / mixed inputs.

## Resolved by spike (during apply)

- AutoCorrect crate too heavy (+1.62 MB dead parser code, no feature flag) → port its rules via the already-present `regex` instead.
- `ferrous-opencc` default features are just `s2t-conversion` + `t2s-conversion` (lean); japanese/full/cli/wasm off.
- `regex v1.12.3` already in the dependency tree via tauri.
