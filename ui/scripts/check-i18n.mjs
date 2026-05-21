// Localization coverage check (zero-dependency, runs under plain `node`).
//
// English (`en.ts`) is the typed source of truth. Every other catalog is a
// `Partial` so the app can defensively fall back to English at runtime — but a
// catalog that is missing *normal UI keys* should be caught before release.
// This script parses the key sets out of each catalog file as text (the
// catalogs are flat objects of `"key": "value"` pairs) and fails if any locale
// omits keys present in the English source.
//
// Usage: `node scripts/check-i18n.mjs` (exit 1 on missing keys).

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const i18nDir = join(here, "..", "src", "i18n");

// Locale files to validate against the English source. Keep in sync with
// `LOCALES` in src/i18n/index.tsx.
const LOCALE_FILES = {
  "zh-TW": "zh-TW.ts",
  "zh-CN": "zh-CN.ts",
  ja: "ja.ts",
  ko: "ko.ts",
  es: "es.ts",
};

// Extract the catalog key set from a catalog source file. Keys are the only
// `"...":` tokens that begin a (whitespace-indented) line; value continuation
// lines start with a quote but are followed by text + `",` rather than `":`.
function extractKeys(file) {
  const text = readFileSync(file, "utf8");
  const keys = new Set();
  const re = /^\s*"([^"]+)":/gm;
  let m;
  while ((m = re.exec(text)) !== null) {
    keys.add(m[1]);
  }
  return keys;
}

const enKeys = extractKeys(join(i18nDir, "en.ts"));
if (enKeys.size === 0) {
  console.error("check-i18n: could not read any keys from en.ts");
  process.exit(2);
}

let failed = false;
for (const [locale, fileName] of Object.entries(LOCALE_FILES)) {
  const keys = extractKeys(join(i18nDir, fileName));
  const missing = [...enKeys].filter((k) => !keys.has(k));
  const extra = [...keys].filter((k) => !enKeys.has(k));
  if (missing.length > 0) {
    failed = true;
    console.error(`\n[${locale}] missing ${missing.length} key(s) present in en.ts:`);
    for (const k of missing) console.error(`  - ${k}`);
  }
  if (extra.length > 0) {
    // Extra keys are not fatal (en may have dropped a key), but worth surfacing.
    console.warn(`\n[${locale}] has ${extra.length} key(s) not in en.ts:`);
    for (const k of extra) console.warn(`  ? ${k}`);
  }
  if (missing.length === 0) {
    console.log(`[${locale}] ok — ${keys.size}/${enKeys.size} keys`);
  }
}

if (failed) {
  console.error("\ncheck-i18n: FAILED — fill the missing keys before release.");
  process.exit(1);
}
console.log(`\ncheck-i18n: ok — all locales cover ${enKeys.size} English keys.`);
