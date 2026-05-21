// English is the fallback locale and the typed source of truth: every other
// catalog is a Partial of these keys and falls back here for anything missing.
export const en = {
  "app.loading": "Loading settings…",
  "app.error.body": "Could not load settings.",
  "app.error.retry": "Retry",

  "language.label": "Language",
  "language.hint": "Display language for the app interface.",
  "language.system": "Follow system",

  "general.section.title": "General",
  "general.section.desc": "Review current status and start dictation with your hotkey.",
  "general.status.title": "Status",
  "general.ready.label": "Ready to dictate",
  "general.ready.hint": "Confirm microphone, permissions, and recognition credential are ready.",
  "general.ready.ok": "ready",
  "general.ready.needsSetup": "needs setup",
  "general.setup.label": "Setup wizard",
  "general.setup.hint": "Re-run setup to configure permissions and the service.",
  "general.setup.button": "Re-run setup wizard",
  "general.setup.opening": "Opening…",
  "general.hotkey.title": "Hotkey",
  "general.hotkey.activation": "Activation",
  "general.hotkey.key": "Key",
  "general.macos.title": "macOS Integration",
  "general.menubar.label": "Menu bar",
  "general.listening.label": "Listening",
  "general.listening.resume": "Resume Listening",
  "general.listening.pause": "Pause Listening",
  "general.launch.label": "Launch at login",
  "general.state.paused": "paused",
  "general.state.listening": "listening",
  "general.state.enabled": "enabled",
  "general.state.disabled": "disabled",
} as const;

export type MessageKey = keyof typeof en;
export type Catalog = Partial<Record<MessageKey, string>>;
