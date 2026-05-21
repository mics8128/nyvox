## Context

`format_mixed_chinese_english` in `crates/nyvox-core/src/post_processing/mod.rs` inserts a space only between CJK and ASCII alphanumeric characters; half-width symbols against CJK (e.g. `82%用到`) are missed. The pipeline already runs spacing unconditionally for all languages. The recognition language enum is `zh` / `en` / `auto`; the UI locale set is en / zh-TW / zh-CN / ja / es (no Korean).

This change sequences after `add-output-script-conversion`: both edit the same post-processing module and the `Voice input settings` enumeration.

## Goals / Non-Goals

**Goals:**

- Fix the CJK↔half-width spacing so half-width symbols against CJK get a boundary space, faithfully.
- Offer punctuation-width (leave-as-is / full-width) and word correction as user settings.
- Default Chinese-oriented formatting on for Chinese locales, off elsewhere; keep all user-overridable.
- Stay faithful: change only spacing, punctuation form, and known-term casing — never wording.

**Non-Goals:**

- Inserting/deciding punctuation from pauses or prosody (recognition or future LLM-cleanup territory).
- A half-width punctuation direction (not natively supported; no custom map this scope).
- Imposing Chinese formatting on Japanese/Korean by default; Korean-specific support.
- Fixing recognition mishearings; spacing code/Markdown markup.

## Decisions

1. **Use AutoCorrect (huacnlee), MIT, pure Rust.** It implements the pangu CJK↔half-width spacing rule set and is actively maintained. Enable **spacing rules only** by default (`space-word`, `space-punctuation`, `space-bracket`, `space-dollar`, `no-space-fullwidth`).

2. **These are Chinese typographic conventions, not universal CJK.** Japanese has no strong Japanese↔Latin spacing convention and different punctuation; Korean word-spaces already and is not a UI language. So default the formatting on for zh locales and off for ja/ko/en/es. For pure English/Spanish the spacing rule is a no-op anyway.

3. **Punctuation width = two options only: leave-as-is / full-width.** Full-width maps to AutoCorrect's `fullwidth` rule. Half-width is dropped: AutoCorrect's half-width rule is English-scoped (not force-all-to-half in Chinese), and building a custom map is out of scope. Default leave-as-is (faithful).

4. **Word correction (spellcheck) is opt-in, default off.** It rewrites known-term casing (github→GitHub); off by default preserves wording. Exposed as a toggle.

5. **Per-feature settings, locale-derived defaults.** `auto_spacing` (bool, on for zh / off otherwise), `punctuation_width` (Off / FullWidth, default Off), `spellcheck` (bool, default Off). Runtime reads the settings; defaults are seeded from locale at first run (consistent with `add-output-script-conversion`).

6. **Post-processing order.** spoken-punctuation → script conversion (other change) → spacing → punctuation-width → optional spellcheck. Keep whitespace, vocabulary, and spoken-punctuation steps.

7. **Faithfulness invariant.** No enabled rule may change the user's wording; only spacing, punctuation form, and known-term casing.

## Risks / Trade-offs

- **AutoCorrect binary weight.** It bundles dictionaries and grammars for many file types; for plain-text-only use this may be heavier than needed, on top of `ferrous-opencc`. Measure in the spike; fallback is porting just the pangu spacing regex into `needs_space_between` (near-zero size, spacing only).
- **Programmatic rule configuration unknown.** Need to confirm AutoCorrect rules can be toggled via its Rust `Config` API (not only a `.autocorrectrc` file). Spike item.
- **Japanese default-off differs from today's always-on spacing** for any CJK+Latin Japanese text — minor and intentional.
- **Over-formatting edge cases.** Mitigate by enabling only the listed rules and testing with real dictation samples.

## Migration Plan

1. Add `autocorrect`; confirm programmatic rule config; build a spacing pass (spacing rules only).
2. Replace/augment `format_mixed_chinese_english` + `cleanup_punctuation_spacing`; wire the three preferences in the defined order.
3. Add settings fields + locale defaults + safe older-file parsing.
4. Add grouped Output UI controls + i18n.
5. Add `cargo-deny` license gate; add tests; run `openspec validate --strict`.

Rollback: default `auto_spacing` off / `punctuation_width` Off / `spellcheck` off, or revert the post-processing patch.

## Open Questions (spike)

- Measure AutoCorrect's binary-size contribution (with `ferrous-opencc` already added); decide AutoCorrect vs porting the pangu spacing regex.
- Confirm AutoCorrect rules are configurable via the Rust library API.
- Confirm the `fullwidth` rule's exact scope on mixed zh/en text.
