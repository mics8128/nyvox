## Context

Recognized text is normalized in `crates/nyvox-core/src/post_processing/mod.rs` (`BasicTextPostProcessor`). Inside `process()`, when the language profile is Traditional or Mixed-Traditional, it calls `simplified_to_traditional`, a hand-written 15-character lookup table. The realtime path post-processes joined segments via `BasicTextPostProcessor::default().process_final(...)` at `src-tauri/src/capture.rs:991`, constructing a fresh processor per final-text call.

Crucially, 繁/簡 is invisible to recognition: `LanguagePreference` has only `TraditionalChinese`, `English`, `MixedTraditionalChineseEnglish`, `Auto`, and `language_preference_code` sends only `zh` / `en` / none. So the output script is a **post-processing output axis**, not a recognition-language axis.

## Goals / Non-Goals

**Goals:**

- Faithful character-form conversion that preserves the user's exact wording.
- Correct one-to-many Simplified→Traditional disambiguation (头发→頭髮 vs 发现→發現).
- User-selectable Off / Traditional / Simplified, defaulted from the UI locale.
- Deterministic; testable; privacy-clean (no logging, no learned personalization).
- Self-contained desktop binary (no native C++/CMake dependency, nothing to ship alongside).

**Non-Goals:**

- Regional vocabulary substitution (`s2twp` / `tw2sp`): 軟件 must NOT become 軟體.
- Japanese/Korean or other-language script conversion.
- Learned personalization, custom prompt tuning loops, or transcript logging.
- Recognition prompt or ASR changes; pause-aware spacing; LLM cleanup (separate concerns).

## Decisions

1. **Use `s2t` / `t2s`, never `s2twp` / `tw2sp`.** OpenCC has two conceptually different dictionary layers: ST/TS *phrase* dicts perform **disambiguation** (same word, correct character form — 头发→頭髮), while TW *phrase/variant* dicts perform **regional vocabulary substitution** (different word — 軟件→軟體). `s2t`/`t2s` use only the disambiguation layer, so the user's word choice is preserved. The "p" configs add the substitution layer and are explicitly excluded.

2. **Crate: `ferrous-opencc`.** Pure Rust, FST-based, OpenCC dictionaries embedded at build time via `include_bytes!` (nothing to ship separately), supports `s2t` and `t2s`, Apache-2.0 (matches OpenCC upstream). Avoids the FFI-to-libopencc path (`opencc-rust`, `opencc-rs`) and its CMake/C++ toolchain distribution pain on macOS/Windows. Runner-up: `opencc-fmmseg` (also pure Rust, embedded). Estimated binary growth ~+1–2 MB.

3. **Output script is an independent setting, not part of `LanguagePreference`.** A new `output_script` enum (Off / Traditional / Simplified) drives conversion. The default is derived from the active locale (zh-TW→Traditional, zh-CN→Simplified, otherwise Off), so it follows the user's language out of the box without enlarging the recognition language enum or conflating two axes.

4. **Converter is a process-level singleton, loaded once.** Dictionaries are embedded but the converter object is built once per direction (e.g. `OnceLock`) and reused. The per-call `BasicTextPostProcessor::default()` at `capture.rs:991` must not reload dictionaries on every utterance.

5. **Apply to partial and final, deterministically.** Conversion runs on both partial and final transcripts (fixed behavior, not a user setting) so the displayed script does not flip mid-session.

6. **Han-only; Off is a true passthrough.** Conversion touches only Han characters; English, digits, punctuation, and non-Han scripts (Japanese kana, Hangul) pass through. Japanese and other non-Chinese locales default to Off so Japanese kanji are not corrupted by Chinese conversion.

## Risks / Trade-offs

- **Isolated ambiguous single char with no phrase context** falls back to the default mapping (e.g. a bare 发 → 發). Rare, and far better than the 15-char table. Acceptable for v1.
- **ASR mishearing the word** is out of scope — OpenCC cannot fix what recognition got wrong; this change only normalizes script faithfully.
- **`ferrous-opencc` is young / single-maintainer.** Mitigated: Apache-2.0, dictionaries vendored in the published crate, trivially forkable; pin the version.
- **Binary +1–2 MB** — negligible for a Tauri app.
- **`t2s` for the Simplified direction**: if the model already emits Simplified, `t2s` is effectively idempotent; if it emits Traditional, it converts character forms with no vocabulary substitution. Confirm on a few strings in the spike.

## Migration Plan

1. Add `ferrous-opencc`; build a converter module exposing faithful `s2t` / `t2s`, loaded once per direction via `OnceLock`.
2. Replace `simplified_to_traditional`; wire the `output_script` preference through post-processing on all paths.
3. Add the `output_script` settings field with a locale-derived default and safe parsing of older files.
4. Add the Output script UI control + i18n in all five languages.
5. Add Rust tests and run `openspec validate --strict`.

Rollback: default `output_script` to Off / route conversion through identity, or revert the post-processing patch.

## Open Questions (spike)

- Confirm `s2t` faithfulness and disambiguation on a representative sample (軟件 preserved; 頭髮 / 發現 correct), and measure the actual binary-size growth with `ferrous-opencc`.
- Confirm `t2s` behavior for the Simplified direction on mixed (already-Simplified vs Traditional) inputs.
