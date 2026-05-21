## Context

Nyvox already has a catalog-based localization system with English as the typed fallback and locale files for `en`, `zh-TW`, `zh-CN`, `ja`, and `es`. The settings layer persists a `locale` string, validates it against `SUPPORTED_LOCALES`, and resolves the `"system"` sentinel in both the UI and native menu/tray surfaces. The active CJK text-output work currently treats Korean as non-Chinese for formatting defaults, which is correct, but it also frames Korean as not a UI language. This change updates the product direction: Korean becomes a first-class UI locale while Korean/Japanese language-specific post-processing remains conservative.

## Goals / Non-Goals

**Goals:**

- Add Korean (`ko`) to supported UI locales.
- Ensure OS locale resolution handles `ko` / `ko-KR` in UI and native Rust surfaces.
- Provide a full Korean message catalog with fallback behavior and coverage checks.
- Keep Korean output defaults safe: no Chinese script conversion, no Chinese auto-spacing, no Chinese punctuation width by default.
- Document Nyvox as CJK-first without overclaiming Japanese/Korean post-processing depth.
- Make future Japanese/Korean language rules contributor-ready and native-review gated.

**Non-Goals:**

- Korean ASR model changes or a separate Korean recognition backend.
- Korean grammar correction, Hangul/Hanja conversion, Korean spacing correction, or honorific/style rewriting.
- Japanese-specific rewrite rules.
- Professional translation certification; initial Korean copy can be product-quality but should remain reviewable.
- Changing Chinese OpenCC/typography behavior from `improve-cjk-text-output`.

## Decisions

1. **Korean locale id is `ko`.**  
   Use the generic Korean BCP-47 base tag in the supported set. `ko-KR` and other OS variants resolve to `ko`, matching the existing pattern for `ja` and `es`.

2. **English remains the typed source of truth.**  
   `ui/src/i18n/en.ts` continues to define the catalog key type. `ko.ts` implements the same key set. Missing Korean keys still fall back to English at runtime, but validation should catch normal UI gaps before release.

3. **Native labels get a small Korean branch.**  
   macOS menu/tray labels are Rust-owned today. Add Korean labels there rather than routing through the React catalog.

4. **Korean defaults are pass-through.**  
   Korean is CJK in product positioning, but not Chinese in formatting behavior. `formatting_defaults_for_locale("ko")` remains `(OutputScript::Off, auto_spacing=false)`. Users may manually enable Chinese formatting settings, but Korean should not receive them by locale default.

5. **CJK-first does not mean guessed JK post-processing.**  
   Chinese has enough product knowledge and direct user direction to ship faithful script/typography rules. Japanese and Korean should get UI support, recognition prompt affordances, diagnostics, and safe pass-through first. Deeper JK rules require native-speaker review and examples before becoming defaults.

6. **Coordinate with active CJK text-output change.**  
   This proposal intentionally supersedes any stale wording that says Korean is not a Nyvox UI language. If both active changes are implemented, the CJK text-output specs/tasks must be reconciled so Korean stays formatting-off by default but appears as a supported UI locale.

## Risks / Trade-offs

- **Translation quality risk** → keep English fallback, add coverage tests, and mark Korean copy as reviewable by native speakers before broad release.
- **Spec conflict with active CJK text-output work** → explicitly update the CJK boundary: Korean is a UI locale, but Chinese formatting defaults remain off for Korean.
- **Overclaiming CJK processing** → phrase product behavior as CJK-first support, not complete Japanese/Korean linguistic post-processing.
- **Native menu strings drift from UI catalog** → add a small test/table check for native locale resolution and labels.
- **Korean text may still need provider prompting** → keep recognition prompt user-editable; do not hard-code Korean rewriting rules in this change.

## Migration Plan

1. Add `ko` to UI locale catalogs and locale resolution.
2. Add `ko` to core `SUPPORTED_LOCALES` and native locale resolution.
3. Add Korean native menu/tray labels.
4. Update settings/spec defaults so Korean remains Chinese-formatting-off by default.
5. Add coverage tests for Korean catalog keys, locale selection, OS locale resolution, and formatting defaults.
6. Reconcile active CJK text-output proposal/spec wording if both changes remain active.

Rollback: remove `ko` from supported locale lists and catalogs; persisted `ko` values normalize back to `"system"` or English fallback through existing unsupported-locale handling.
