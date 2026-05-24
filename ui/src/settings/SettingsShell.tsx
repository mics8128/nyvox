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
    <div className="flex min-h-screen flex-col sm:flex-row bg-surface text-text">
      {/* Sidebar Pane (collapses to top-nav on mobile) */}
      <aside className="flex flex-col border-b border-border sm:border-b-0 sm:border-r bg-surface-elevated/10 w-full sm:w-60 shrink-0 sticky top-0 z-10 sm:h-screen p-4 sm:p-5 max-[640px]:py-3 max-[640px]:px-4 max-[640px]:bg-surface/95 max-[640px]:backdrop-blur-md">
        <div className="flex sm:flex-col justify-between items-center sm:items-stretch gap-4 mb-4 sm:mb-6">
          <div className="text-lg font-bold tracking-[0.02em] text-text">Nyvox</div>
          <div className="relative w-44 sm:w-full">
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
              <div className="absolute right-0 sm:left-0 top-full z-20 mt-1 w-72 max-w-[80vw] sm:w-full overflow-hidden rounded-card border border-border bg-surface-elevated shadow-pop">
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
          className="flex sm:flex-col gap-1 overflow-x-auto max-[640px]:-mx-4 max-[640px]:px-4"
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
                  "relative whitespace-nowrap text-left text-sm transition-all duration-150 rounded-lg focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent",
                  "sm:w-full sm:px-3 sm:py-2",
                  "max-[640px]:border-b-2 max-[640px]:px-3 max-[640px]:py-2",
                  isActive
                    ? "sm:bg-surface-input sm:font-semibold text-text sm:shadow-xs border-accent max-[640px]:border-b-2 sm:border-0"
                    : "border-transparent text-text-muted hover:text-text hover:bg-surface-input/30",
                  tab.advanced && "italic sm:pl-5",
                )}
              >
                {isActive && (
                  <span className="hidden sm:inline-block absolute left-1.5 top-1/2 -translate-y-1/2 w-1 h-4 rounded-full bg-accent" />
                )}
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
      </aside>

      <main
        role="tabpanel"
        id={`panel-${active}`}
        aria-labelledby={`tab-${active}`}
        tabIndex={0}
        className="flex-1 overflow-y-auto px-6 py-8 sm:px-8 focus-visible:outline-none max-w-3xl sm:mx-auto w-full"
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
