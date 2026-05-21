## Context

Recognized text is normalized in `crates/nyvox-core/src/post_processing/mod.rs` (`BasicTextPostProcessor`). Today it runs a 15-char `simplified_to_traditional` table and a `format_mixed_chinese_english` spacing pass that only handles CJK↔ASCII-alphanumeric. The realtime path post-processes joined segments via `BasicTextPostProcessor::default().process_final(...)` at `src-tauri/src/capture.rs:991`, building a fresh processor per call. `LanguagePreference` is only `TraditionalChinese` / `English` / `MixedTraditionalChineseEnglish` / `Auto`; recognition sends `zh`/`en`/none, so 繁/簡 and typography are output concerns, not recognition concerns. UI locales: en / zh-TW / zh-CN / ja / es (no Korean).

This change merges what were two tightly-coupled changes (script conversion + symbol spacing): they edit the same module, add settings to the same store, and both modify the same `Voice input settings` requirement. Combining them avoids forced sequencing and a fragile spec-restate reconciliation.

## Goals / Non-Goals

**Goals:**

- Faithful 繁/簡 character-form conversion with correct one-to-many disambiguation; user-selectable Off / Traditional / Simplified.
- Complete, faithful CJK↔half-width spacing (fix the `%` bug); user-selectable punctuation-width and word correction.
- Locale-derived defaults; deterministic; privacy-clean (no logging/learning); self-contained binary.

**Non-Goals:**

- Regional vocabulary substitution (`s2twp`/`tw2sp`): 軟件 must NOT become 軟體.
- Deciding/inserting punctuation from pauses or prosody (recognition or future LLM-cleanup territory; AutoCorrect does not judge 句號 vs 逗號).
- Japanese/Korean script conversion or imposing Chinese typography on them by default; Korean-specific support.
- Fixing recognition mishearings; spacing code/Markdown; learned personalization or transcript logging.

## Decisions

1. **Faithful conversion: `s2t`/`t2s`, never `s2twp`/`tw2sp`.** OpenCC's ST/TS phrase dicts do **disambiguation** (same word, correct char form — 头发→頭髮); the TW phrase/variant dicts do **regional substitution** (different word — 軟件→軟體). Use only the former. `s2t`/`t2s` are dictionary-based, so they handle one-to-many mappings correctly and keep the user's wording.

2. **Crate: `ferrous-opencc`** (pure Rust, FST, OpenCC dicts embedded, supports `s2t`/`t2s`, Apache-2.0). Avoids FFI-to-libopencc CMake/C++ distribution pain. ~+1–2 MB binary.

3. **Spacing: `autocorrect`** (MIT, pure Rust, pangu-style). Enable **spacing rules only** by default (`space-word`, `space-punctuation`, `space-bracket`, `space-dollar`, `no-space-fullwidth`). Dictation targets are casual prose, so the "don't run on markup" caveat does not apply.

4. **Output script and typography are output axes, independent of `LanguagePreference`.** New settings drive them via an extended `TextProfile`; defaults derived from the concrete active locale. The stored locale may be a `system` sentinel — resolve it to the OS locale first, and default to Off/off when the resolved locale is not Chinese.

5. **Punctuation width = two options only (leave-as-is / full-width).** Full uses AutoCorrect's `fullwidth` rule. Half-width dropped: not natively supported in Chinese, custom map out of scope. Default leave-as-is (faithful).

6. **Word correction (spellcheck) opt-in, default off** (it rewrites known-term casing, e.g. github→GitHub).

7. **Chinese-typography features default off for non-Chinese locales** (ja/ko/en/es). For pure en/es the spacing rule is a no-op anyway; for Japanese the convention is weak and punctuation differs.

8. **Converters as process-level `OnceLock` singletons**, loaded once; the per-call processor at `capture.rs:991` must not reload dictionaries.

9. **Post-processing order (final-only):** whitespace-normalize → vocabulary → spoken-punctuation → script conversion → spacing → punctuation-width → optional spellcheck, applied to the final inserted transcript. The live partial preview is shown as-recognized and replaced by the formatted final in one update — this avoids phrase-level OpenCC revising already-displayed partial text. Han-only; non-Han passes through.

10. **Faithfulness invariant:** no enabled rule changes the user's wording — only character form, spacing, punctuation form, and known-term casing.

## Risks / Trade-offs

- **Binary size:** `ferrous-opencc` (~+1–2 MB) plus `autocorrect` (bundles dicts/grammars; may be heavier than needed for plain text). Measure in the spike against an acceptance threshold (reconsider AutoCorrect if combined growth exceeds ~3–4 MB); fallback for spacing is porting just the pangu regex into `needs_space_between`.
- **AutoCorrect rule config via Rust API** (not only `.autocorrectrc`) is unconfirmed — spike item.
- **Isolated ambiguous single char without phrase context** falls back to a default mapping (e.g. bare 发→發); rare, far better than the toy table.
- **ASR mishearing** is out of scope; **Japanese default-off** differs slightly from today's always-on spacing (intentional).
- `ferrous-opencc` is young/single-maintainer — pin version; Apache-2.0 with vendored dicts, forkable.

## Migration Plan

1. Add `ferrous-opencc` + `autocorrect`; build converter (OnceLock per OpenCC direction) and a spacing pass (spacing rules only); confirm AutoCorrect rule config.
2. Replace `simplified_to_traditional` and the spacing/cleanup passes; wire the four preferences in the defined order.
3. Add settings fields + locale defaults + safe older-file parsing.
4. Add Output UI (script control + grouped formatting controls) + i18n.
5. Add `cargo-deny` license gate; add tests; run `openspec validate --strict`.

Rollback: default Output script Off, Auto spacing off, Punctuation width Off, spellcheck off (text passes through), or revert the post-processing patch.

## Open Questions (spike)

- Confirm `s2t` faithfulness/disambiguation on a sample (軟件 preserved; 頭髮/發現 correct) and measure combined binary growth (`ferrous-opencc` + `autocorrect`); decide AutoCorrect vs porting the pangu spacing regex.
- Confirm AutoCorrect's spacing rules can be toggled via its Rust library API and the `fullwidth` rule's scope on mixed zh/en text.
- Confirm `t2s` behavior for the Simplified direction on mixed inputs.
