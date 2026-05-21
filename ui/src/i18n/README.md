# Localization catalogs & CJK positioning

Nyvox is **CJK-first**: Chinese, Japanese, and Korean are all first-class UI
locales, and English (`en.ts`) is the typed source of truth and runtime
fallback. This note explains how to add and review a locale, and the deliberate
boundary around language-specific *text processing*.

## Supported locales

`LOCALES` in [`index.tsx`](./index.tsx) is the single source of the offered set
and its display order (CJK-first):

```
zh-TW · en · zh-CN · ja · ko · es
```

The same set is mirrored on the Rust side in
`crates/nyvox-core/src/settings/mod.rs` (`SUPPORTED_LOCALES`) and in native
menu/tray labels + OS-locale resolution in `src-tauri/src/lib.rs`
(`tray_labels`, `resolve_native_locale`). Keep all three in sync.

## Adding a locale catalog

1. Copy an existing catalog (e.g. `ja.ts`) to `<tag>.ts` and translate every
   value. The file is typed `Partial<Catalog>` so a missing key falls back to
   English at runtime — but **release validation requires full coverage**.
2. Register the locale in `index.tsx`: import the catalog, then add the tag to
   `LOCALES`, `LOCALE_NAMES` (readable endonym, e.g. `한국어`), and `CATALOGS`.
   Add an OS-locale branch in `resolveLocale` for the bare language subtag.
3. Mirror it on the Rust side: add the tag to `SUPPORTED_LOCALES`, a
   `tray_labels` branch, and a `resolve_native_locale` branch.
4. Run the coverage check and the type check:

   ```bash
   pnpm --dir ui check:i18n     # fails if any catalog misses an en.ts key
   pnpm --dir ui build          # tsc + vite
   ```

`check:i18n` ([`scripts/check-i18n.mjs`](../../scripts/check-i18n.mjs)) is the
release gate: it parses every catalog and fails on keys present in `en.ts` but
missing elsewhere.

## CJK text-processing boundary (read before adding rules)

Being a UI locale is **not** the same as having language-specific output
processing. The two are intentionally decoupled:

- **Chinese** ships faithful built-in processing: 繁/簡 character-form
  conversion (OpenCC `s2t`/`t2s`, *form only — never wording substitution*),
  CJK↔Latin auto-spacing, and full-width punctuation. See
  `crates/nyvox-core/src/post_processing/`.
- **Japanese and Korean** are first-class UI/recognition locales but **pass
  through** by default — no Chinese script conversion, no Chinese spacing/
  punctuation rules, no Hangul/Hanja conversion, no grammar/honorific/style
  rewriting. This is guarded by tests such as
  `korean_text_passes_through_unchanged_by_default` and
  `korean_hangul_is_not_chinese_script_converted_or_spaced`.

### Proposing future Japanese/Korean rules

Any change that adds JK language-specific post-processing (spacing correction,
Hanja conversion, grammar/honorific/style rewriting) **must**:

1. Include **native-speaker or domain-reviewed** example fixtures and tests
   (add them alongside the existing pass-through tests in `post_processing`),
   and
2. Keep the rule **off by default** until reviewed — defaults must never silently
   rewrite a user's words. This mirrors Nyvox's core faithfulness principle.

There is intentionally **no** seeded Korean (or Japanese) recognition prompt:
the recognition prompt defaults to a clearable Traditional-Chinese hint
(`DEFAULT_TRADITIONAL_CHINESE_PROMPT`) regardless of UI locale, and no hidden
Korean grammar/spacing/Hanja/honorific instructions are added.
