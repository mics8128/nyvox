## Context

Nyvox is a Tauri + React app. All user-facing text is hard-coded in Traditional Chinese: across `ui/src/settings/**` (sections, `OnboardingWizard`, shared `components`), the HUD UI, and the Rust commands in `src-tauri/src/lib.rs` that return localized strings directly (e.g. `hotkey_error_message`, `StableErrorCode` surfacing, `save_*` errors). The backend already uses stable internal codes in places (e.g. `reserved-hotkey-single-key`, `StableErrorCode`), which makes a code-driven localization model a natural fit. Settings persist through `crates/nyvox-core/src/settings`.

## Goals / Non-Goals

**Goals:**
- One keyed message catalog per locale with default-locale fallback, covering all UI surfaces (settings, onboarding, HUD).
- Locale from OS detection plus a persisted user override applied without restart.
- Backend returns stable codes for user-facing results; the UI owns the wording.
- Easy to add a locale (drop in a catalog) without touching components.

**Non-Goals:**
- Professional translation review (non-zh-TW catalogs may start provisional, marked for review).
- Right-to-left layouts.
- Any feature work beyond localization.

## Decisions

1. **Keyed catalog + lightweight provider, not a heavy i18n framework.**
   Use a small typed message catalog (a record per locale keyed by stable message ids) plus a React context/hook (`t(key, params)`). The English (`en`) catalog is the typed source of truth, so missing keys are caught at build time; runtime lookups in any other locale fall back to `en`. This keeps the bundle small and avoids coupling to a large dependency. (`zh-TW`, the current authored language, is migrated to a full catalog alongside `en`.)

   Alternative considered: `i18next`/`react-intl`. Rejected for now — heavier than needed for a fixed key set and a handful of locales; the typed-record approach gives compile-time safety for the default locale.

2. **Backend returns stable codes; the UI localizes.**
   User-facing command results become stable codes (the hotkey errors already are internally). Move the zh-TW wording out of `hotkey_error_message` and the `StableErrorCode`→message mapping into the UI catalog. Commands return `{ code, params? }` (or a bare code string where no params are needed). The UI maps code→catalog entry. An unknown code renders a generic localized fallback.

   Alternative considered: backend holds catalogs and localizes by a passed locale. Rejected — splits translations across two languages/runtimes and duplicates the catalog; the UI is the single source of wording.

3. **Locale source: OS detection + persisted override; `en` fallback.**
   Add a persisted `locale` preference in core settings (default: a sentinel "system"). On load, resolve: stored override if set, else nearest supported match to the OS locale, else `en`. A backend command exposes the resolved locale and the system locale; a setter persists the override and the UI re-renders. The HUD reads the same resolved locale (shared settings) so all windows match.

   Alternative considered: store only the concrete locale (no "system" sentinel). Rejected — keeping a "follow system" option is friendlier and survives OS-language changes.

4. **Display labels that embed language go through the catalog.**
   Modifier display (e.g. 右 Command) and any other language-bearing labels resolve via catalog keys/parameters so they stay consistent per locale, keeping the Rust/TS display label parity already established but sourcing words from the catalog.

## Risks / Trade-offs

- Large mechanical surface (every string) → do it section by section behind the catalog so partial migration still renders (untranslated keys fall back), and add a check/list of remaining hard-coded strings.
- Backend message refactor could change command return shapes consumed by the UI → keep the change additive where possible (return code; UI tolerates legacy strings during migration) and update `ui/src/lib` error handling in lockstep.
- Provisional translations may be wrong → mark non-zh-TW catalogs as review-pending and keep zh-TW authoritative.
- HUD is a separate window/bundle → ensure it reads the same persisted locale and catalog.

## Migration Plan

1. Add the `locale` setting (default "system") and backend get/set + system-locale resolution commands.
2. Add the catalog infrastructure (per-locale files, provider/hook, fallback) and the typed key set.
3. Migrate UI strings to catalog keys section by section (settings, onboarding, shared components, HUD).
4. Convert backend user-facing results to stable codes; move their wording into the catalog and update `ui/src/lib` mapping.
5. Add the Language control in General settings.
6. Validate with `cargo test --workspace`, `pnpm --dir ui build`, `openspec validate --all --strict`, and a manual locale-switch pass.

Rollback: keep zh-TW as default and authoritative; reverting the catalog wiring restores current behavior since zh-TW text is preserved as the default catalog.

## Resolved Decisions

- Fallback locale for missing keys and for an unsupported OS locale is English (`en`); `en` is the typed source of truth, `zh-TW` is migrated to a full catalog alongside it.
- No "provisional" labels in the picker — all locales (`en`, `zh-CN`, `ja`, `es`) are translated outright for the initial release.
