import { useEffect, useMemo, useRef, useState } from "react";
import type { Loadable, UiDiagnostics, UiSettings } from "../lib/types";
import { useT } from "../i18n";
import { cx, SearchField } from "./components";
import { SECTIONS, SETTINGS_REGISTRY, type SectionId } from "./registry";
import { GeneralSection } from "./sections/GeneralSection";
import { RecognitionSection } from "./sections/RecognitionSection";
import { InputSection } from "./sections/InputSection";
import { OutputSection } from "./sections/OutputSection";
import { PrivacySection } from "./sections/PrivacySection";
import { DiagnosticsSection } from "./sections/DiagnosticsSection";
import { AboutSection } from "./sections/AboutSection";

export function SettingsShell(props: {
  settings: UiSettings;
  diagnostics: Loadable<UiDiagnostics>;
  onReloadDiagnostics: () => void;
  onSettingsChanged: (updated: UiSettings) => void;
}) {
  const { settings, diagnostics, onReloadDiagnostics, onSettingsChanged } = props;
  const t = useT();
  const [selected, setSelected] = useState<SectionId>("general");
  const [query, setQuery] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [pendingFocus, setPendingFocus] = useState<string | null>(null);
  const tabRefs = useRef<Map<SectionId, HTMLButtonElement>>(new Map());

  // Visible tabs: Diagnostics (advanced) only under developer mode.
  const tabs = useMemo(
    () => SECTIONS.filter((s) => !s.devOnly || settings.developer_mode),
    [settings.developer_mode],
  );

  // If developer mode was turned off while Diagnostics was open, fall back.
  const active: SectionId =
    selected === "diagnostics" && !settings.developer_mode ? "general" : selected;

  // Search matches by visible label, derived from the same localized source as
  // the UI; dev-only entries never surface unless developer mode is on.
  const results = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return SETTINGS_REGISTRY.filter(
      (entry) =>
        (!entry.devOnly || settings.developer_mode) &&
        t(entry.labelKey).toLowerCase().includes(q),
    ).slice(0, 8);
  }, [query, settings.developer_mode, t]);

  // After navigating from a search result, focus the matched control if it has
  // a stable focus target.
  useEffect(() => {
    if (!pendingFocus) return;
    const el = document.getElementById(pendingFocus);
    if (el) {
      const selector = "input, select, textarea, button, [tabindex]";
      const target = el.matches(selector) ? el : el.querySelector<HTMLElement>(selector);
      target?.focus();
    }
    setPendingFocus(null);
  }, [active, pendingFocus]);

  function selectResult(section: SectionId, focusTargetId?: string) {
    setSelected(section);
    setQuery("");
    setSearchOpen(false);
    if (focusTargetId) setPendingFocus(focusTargetId);
  }

  // Arrow-key roving across the tab bar with automatic activation.
  function onTabKeyDown(e: React.KeyboardEvent, index: number) {
    let next = index;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") next = (index + 1) % tabs.length;
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp")
      next = (index - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = tabs.length - 1;
    else return;
    e.preventDefault();
    const target = tabs[next];
    setSelected(target.id);
    tabRefs.current.get(target.id)?.focus();
  }

  return (
    <div className="flex min-h-screen flex-col bg-surface text-text">
      <header className="sticky top-0 z-10 border-b border-border bg-surface/90 backdrop-blur">
        <div className="mx-auto w-full max-w-3xl px-6 pt-4">
          <div className="mb-3 flex items-center justify-between gap-4">
            <div className="text-lg font-bold tracking-[0.02em] text-text">Nyvox</div>
            <div className="relative w-60 max-[520px]:w-40">
              <SearchField
                value={query}
                placeholder={t("search.placeholder")}
                aria-label={t("search.aria")}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setSearchOpen(true);
                }}
                onFocus={() => setSearchOpen(true)}
                onBlur={() => setTimeout(() => setSearchOpen(false), 120)}
              />
              {searchOpen && query.trim() ? (
                <div className="absolute right-0 top-full z-20 mt-1 w-72 max-w-[80vw] overflow-hidden rounded-card border border-border bg-surface-elevated shadow-pop">
                  {results.length === 0 ? (
                    <div className="px-3 py-2 text-sm text-text-faint">{t("search.noResults")}</div>
                  ) : (
                    <ul className="max-h-72 overflow-y-auto py-1">
                      {results.map((entry) => (
                        <li key={`${entry.section}:${entry.labelKey}`}>
                          <button
                            type="button"
                            className="flex w-full items-center justify-between gap-3 px-3 py-2 text-left text-sm text-text hover:bg-surface-input"
                            onMouseDown={(e) => {
                              // mousedown beats the input's blur so the click lands.
                              e.preventDefault();
                              selectResult(entry.section, entry.focusTargetId);
                            }}
                          >
                            <span className="truncate">{t(entry.labelKey)}</span>
                            <span className="shrink-0 text-xs text-text-faint">
                              {t(SECTIONS.find((s) => s.id === entry.section)!.labelKey)}
                            </span>
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              ) : null}
            </div>
          </div>

          <div
            role="tablist"
            aria-label={t("nav.aria")}
            className="flex gap-1 overflow-x-auto"
          >
            {tabs.map((tab, index) => {
              const isActive = active === tab.id;
              return (
                <button
                  key={tab.id}
                  ref={(el) => {
                    if (el) tabRefs.current.set(tab.id, el);
                    else tabRefs.current.delete(tab.id);
                  }}
                  role="tab"
                  id={`tab-${tab.id}`}
                  aria-selected={isActive}
                  aria-controls={`panel-${tab.id}`}
                  tabIndex={isActive ? 0 : -1}
                  onClick={() => setSelected(tab.id)}
                  onKeyDown={(e) => onTabKeyDown(e, index)}
                  className={cx(
                    "relative whitespace-nowrap border-b-2 px-3 py-2.5 text-sm transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent",
                    isActive
                      ? "border-accent font-semibold text-text"
                      : "border-transparent text-text-muted hover:text-text",
                    tab.advanced && "ml-1 italic",
                  )}
                >
                  {t(tab.labelKey)}
                  {tab.advanced ? (
                    <span className="ml-1.5 rounded-full border border-border px-1.5 py-px text-[0.6rem] not-italic text-text-faint align-middle">
                      {t("nav.advanced")}
                    </span>
                  ) : null}
                </button>
              );
            })}
          </div>
        </div>
      </header>

      <main
        role="tabpanel"
        id={`panel-${active}`}
        aria-labelledby={`tab-${active}`}
        tabIndex={0}
        className="mx-auto w-full max-w-3xl flex-1 px-6 py-7 focus-visible:outline-none"
      >
        {active === "general" && (
          <GeneralSection
            settings={settings}
            diagnostics={diagnostics}
            onSettingsChanged={onSettingsChanged}
          />
        )}
        {active === "recognition" && (
          <RecognitionSection
            settings={settings}
            diagnostics={diagnostics}
            onSaved={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {active === "input" && (
          <InputSection
            settings={settings}
            onSettingsChange={(updated) => {
              onSettingsChanged(updated);
              onReloadDiagnostics();
            }}
          />
        )}
        {active === "output" && (
          <OutputSection settings={settings} onSettingsChanged={onSettingsChanged} />
        )}
        {active === "privacy" && (
          <PrivacySection
            settings={settings}
            diagnostics={diagnostics}
            onSettingsChanged={onSettingsChanged}
          />
        )}
        {active === "diagnostics" && settings.developer_mode && (
          <DiagnosticsSection diagnostics={diagnostics} onReload={onReloadDiagnostics} />
        )}
        {active === "about" && (
          <AboutSection settings={settings} onSettingsChanged={onSettingsChanged} />
        )}
      </main>
    </div>
  );
}
