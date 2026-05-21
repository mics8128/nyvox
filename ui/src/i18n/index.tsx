import { createContext, useContext, useMemo, type ReactNode } from "react";
import { en, type Catalog, type MessageKey } from "./en";
import { zhTW } from "./zh-TW";
import { zhCN } from "./zh-CN";
import { ja } from "./ja";
import { ko } from "./ko";
import { es } from "./es";

// CJK-first ordering: Nyvox leads with Chinese/Japanese/Korean, with English as
// the fallback/source-of-truth catalog. Selection-display order follows this list.
export const LOCALES = ["zh-TW", "en", "zh-CN", "ja", "ko", "es"] as const;
export type Locale = (typeof LOCALES)[number];

export const LOCALE_NAMES: Record<Locale, string> = {
  "zh-TW": "繁體中文",
  en: "English",
  "zh-CN": "简体中文",
  ja: "日本語",
  ko: "한국어",
  es: "Español",
};

const CATALOGS: Record<Locale, Catalog> = {
  "zh-TW": zhTW,
  en,
  "zh-CN": zhCN,
  ja,
  ko,
  es,
};

export type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

function isLocale(value: string): value is Locale {
  return (LOCALES as readonly string[]).includes(value);
}

function format(text: string, params?: Record<string, string | number>): string {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (_, key) => (key in params ? String(params[key]) : `{${key}}`));
}

// Resolve the stored preference ("system" or a tag) against the OS/browser
// language to a concrete supported locale, falling back to English.
export function resolveLocale(stored: string): Locale {
  if (stored !== "system" && isLocale(stored)) return stored;
  const sys = (typeof navigator !== "undefined" ? navigator.language : "") || "";
  if (isLocale(sys)) return sys;
  const lower = sys.toLowerCase();
  if (lower.startsWith("zh")) {
    return lower.includes("tw") || lower.includes("hk") || lower.includes("hant")
      ? "zh-TW"
      : "zh-CN";
  }
  if (lower.startsWith("ja")) return "ja";
  if (lower.startsWith("ko")) return "ko";
  if (lower.startsWith("es")) return "es";
  return "en";
}

// Non-hook translator for code outside the provider (e.g. the loading screen).
export function translator(locale: Locale): Translate {
  const catalog = CATALOGS[locale] ?? {};
  return (key, params) => format(catalog[key] ?? en[key] ?? key, params);
}

const I18nContext = createContext<{ locale: Locale; t: Translate }>({
  locale: "en",
  t: translator("en"),
});

export function I18nProvider(props: { locale: Locale; children: ReactNode }) {
  const value = useMemo(
    () => ({ locale: props.locale, t: translator(props.locale) }),
    [props.locale],
  );
  return <I18nContext.Provider value={value}>{props.children}</I18nContext.Provider>;
}

export function useT(): Translate {
  return useContext(I18nContext).t;
}

export function useLocale(): Locale {
  return useContext(I18nContext).locale;
}
