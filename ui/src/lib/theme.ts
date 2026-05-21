// Shared theme module for both webview entries (settings + HUD).
//
// Two concepts are kept distinct (decision 2):
//   - preference: the persisted user choice ∈ {system, light, dark}
//   - effective:  the per-window resolved appearance ∈ {light, dark}
//
// The canonical preference lives in the backend settings store (settings.json);
// localStorage is only a NON-authoritative cache so the first paint is correct
// before the async settings read returns (decision 7 / no-FOUC).

export type ThemePreference = "system" | "light" | "dark";
export type EffectiveTheme = "light" | "dark";

// Mirrors the backend `theme-changed` event payload.
export type ThemeChangedPayload = {
  preference: ThemePreference;
  effective: EffectiveTheme;
  revision: number;
};

// Must match the inline bootstrap script in index.html / hud.html.
export const THEME_CACHE_KEY = "nyvox.theme.preference";

const DARK_QUERY = "(prefers-color-scheme: dark)";

export function isThemePreference(value: unknown): value is ThemePreference {
  return value === "system" || value === "light" || value === "dark";
}

export function normalizePreference(value: unknown): ThemePreference {
  return isThemePreference(value) ? value : "system";
}

function canMatchMedia(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function";
}

/** Live OS appearance — never a cached snapshot (decision 2). */
export function systemPrefersDark(): boolean {
  return canMatchMedia() && window.matchMedia(DARK_QUERY).matches;
}

/** Resolve a preference to the concrete effective theme using the live OS state. */
export function resolveEffective(preference: ThemePreference): EffectiveTheme {
  if (preference === "system") return systemPrefersDark() ? "dark" : "light";
  return preference;
}

/** Write the effective theme to the DOM (`<html data-theme>`). */
export function applyEffective(effective: EffectiveTheme): void {
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("data-theme", effective);
  }
}

export function readCachedPreference(): ThemePreference {
  try {
    return normalizePreference(localStorage.getItem(THEME_CACHE_KEY));
  } catch {
    return "system";
  }
}

export function writeCachedPreference(preference: ThemePreference): void {
  try {
    localStorage.setItem(THEME_CACHE_KEY, preference);
  } catch {
    // Private mode / storage disabled — the backend store stays authoritative.
  }
}

/**
 * Synchronous first-paint bootstrap: derive the effective theme from the
 * non-authoritative cache (or `system`) and apply it before React mounts. The
 * authoritative settings value reconciles this shortly after (decision 7).
 */
export function bootstrapTheme(): EffectiveTheme {
  const effective = resolveEffective(readCachedPreference());
  applyEffective(effective);
  return effective;
}

/**
 * Apply a canonical preference locally: cache it and write the derived effective
 * theme. Returns the effective theme that was applied.
 */
export function applyPreference(preference: ThemePreference): EffectiveTheme {
  writeCachedPreference(preference);
  const effective = resolveEffective(preference);
  applyEffective(effective);
  return effective;
}

/**
 * Subscribe to OS appearance changes. The handler only re-applies while the
 * current preference (read live via `getPreference`) is "system", so an explicit
 * light/dark choice ignores OS changes (decision 2 / task 2.3).
 */
export function watchSystemTheme(getPreference: () => ThemePreference): () => void {
  if (!canMatchMedia()) return () => {};
  const mql = window.matchMedia(DARK_QUERY);
  const handler = () => {
    if (getPreference() === "system") {
      applyEffective(systemPrefersDark() ? "dark" : "light");
    }
  };
  mql.addEventListener("change", handler);
  return () => mql.removeEventListener("change", handler);
}

function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Subscribe to the backend `theme-changed` broadcast and apply it everywhere
 * (settings + HUD share this path, decision 7). Older events are ignored using
 * the monotonic `revision`. Returns an unsubscribe function.
 */
export async function listenThemeChanged(
  onChange: (payload: ThemeChangedPayload) => void,
): Promise<() => void> {
  if (!hasTauriRuntime()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  let lastRevision = -1;
  const unlisten = await listen<ThemeChangedPayload>("theme-changed", (event) => {
    const payload = event.payload;
    if (typeof payload.revision === "number" && payload.revision < lastRevision) {
      return; // stale event — a newer change already applied.
    }
    lastRevision = payload.revision ?? lastRevision;
    const preference = normalizePreference(payload.preference);
    writeCachedPreference(preference);
    applyEffective(resolveEffective(preference));
    onChange({ ...payload, preference, effective: resolveEffective(preference) });
  });
  return unlisten;
}
