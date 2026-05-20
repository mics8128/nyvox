import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { cancelActiveSession, dismissHud, retryInsertion } from "../lib/api";
import type { SessionEventPayload } from "../lib/types";
import { MiniTheme } from "./themes/MiniTheme";
import type { HudView } from "./themes/types";

const WAVE_BARS = 9;
const Theme = MiniTheme;

const INITIAL: HudView = {
  state: "idle",
  partial: "",
  finalText: "",
  preserved: "",
  errorCode: null,
  message: null,
  endpointHost: null,
  levels: new Array(WAVE_BARS).fill(0),
};

function reduce(view: HudView, ev: SessionEventPayload): HudView {
  const next: HudView = { ...view, state: ev.hud_state };
  if (ev.endpoint_host) next.endpointHost = ev.endpoint_host;
  if (ev.error_code !== undefined) next.errorCode = ev.error_code ?? null;
  if (ev.message !== undefined) next.message = ev.message ?? null;

  switch (ev.kind) {
    case "audio-level": {
      const level = typeof ev.normalized_level === "number" ? ev.normalized_level : 0;
      next.levels = [...view.levels.slice(1), Math.max(0, Math.min(1, level))];
      // audio-level events should not promote out of recording.
      next.state = view.state === "idle" ? ev.hud_state : view.state;
      break;
    }
    case "partial-transcript":
      if (typeof ev.text === "string") next.partial = ev.text;
      break;
    case "final-transcript":
      if (typeof ev.text === "string") next.finalText = ev.text;
      break;
    default:
      break;
  }

  // Failure preserves whatever text exists for the recovery card.
  if (next.state === "failed-with-text" && typeof ev.text === "string") {
    next.preserved = ev.text;
  }

  if (next.state === "recording" && view.state !== "recording") {
    next.partial = "";
    next.finalText = "";
    next.preserved = "";
    next.errorCode = null;
    next.message = null;
    next.levels = new Array(WAVE_BARS).fill(0);
  }
  return next;
}

function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function HudRoot() {
  const [view, setView] = useState<HudView>(INITIAL);
  const viewRef = useRef(view);
  viewRef.current = view;

  useEffect(() => {
    const canUseTauri = hasTauriRuntime();
    const unlisten = canUseTauri
      ? listen<SessionEventPayload>("session-event", (event) => {
          setView((current) => reduce(current, event.payload));
        })
      : Promise.resolve(() => {});

    // DEV-only visual fixture, dynamically imported so it never enters the
    // production bundle. Enable with hud.html?debug=1 during `vite dev`.
    let stopDebug: (() => void) | undefined;
    if (import.meta.env.DEV && new URLSearchParams(location.search).get("debug") === "1") {
      import("./debugFixture").then(({ startDebugFixture }) => {
        stopDebug = startDebugFixture((payload) =>
          setView((current) => reduce(current, payload)),
        );
      });
    }

    return () => {
      unlisten.then((fn) => fn());
      stopDebug?.();
    };
  }, []);

  // Resize HUD window based on actual DOM height
  useEffect(() => {
    if (view.state === "idle" || !hasTauriRuntime()) return;

    const observer = new ResizeObserver(() => {
      const element = document.querySelector(".hud-pill, .hud-recovery");
      if (element) {
        const height = element.getBoundingClientRect().height + 12; // 12px padding
        invoke("adjust_hud_height", { height });
      }
    });

    const element = document.querySelector(".hud-pill, .hud-recovery");
    if (element) {
      observer.observe(element);
    }

    return () => {
      observer.disconnect();
    };
  }, [view.state]);

  if (view.state === "idle") {
    // Nothing to show; the Rust side keeps the window hidden in this state.
    return null;
  }

  if (view.state === "failed-with-text") {
    return (
      <Theme.RecoveryCard
        view={view}
        onCopy={() => navigator.clipboard.writeText(view.preserved)}
        onRetry={(text) => retryInsertion(text)}
        onClose={() => dismissHud()}
      />
    );
  }

  return <Theme.Pill view={view} onCancel={() => cancelActiveSession()} />;
}
