import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { cancelActiveSession, dismissHud, retryInsertion } from "../lib/api";
import type { HudState, SessionEventPayload } from "../lib/types";

const WAVE_BARS = 9;

type HudView = {
  state: HudState;
  partial: string;
  finalText: string;
  preserved: string;
  errorCode: string | null;
  message: string | null;
  endpointHost: string | null;
  levels: number[];
};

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

export function HudRoot() {
  const [view, setView] = useState<HudView>(INITIAL);
  const viewRef = useRef(view);
  viewRef.current = view;

  useEffect(() => {
    const unlisten = listen<SessionEventPayload>("session-event", (event) => {
      setView((current) => reduce(current, event.payload));
    });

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
    if (view.state === "idle") return;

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
    return <RecoveryCard view={view} />;
  }

  return <Pill view={view} />;
}

function Pill(props: { view: HudView }) {
  const { view } = props;
  return (
    <div className={`hud-pill state-${view.state}`} role="status" aria-live="polite">
      <StateGlyph state={view.state} levels={view.levels} />
      <div className="hud-text">
        <div className="hud-line">
          {view.state === "success" ? (view.message || "完成") : label(view.state)}
        </div>
        {view.state === "recognizing" && (
          <div className="hud-partial">{view.partial || "辨識中…"}</div>
        )}
        {view.state === "success" && view.finalText && (
          <div className="hud-final">{view.finalText}</div>
        )}
        {view.endpointHost && view.state !== "success" && (
          <div className="hud-host">{view.endpointHost}</div>
        )}
      </div>
      {(view.state === "recording" || view.state === "recognizing") && (
        <button className="hud-cancel" onClick={() => cancelActiveSession()} aria-label="Cancel">
          ✕
        </button>
      )}
    </div>
  );
}

function RecoveryCard(props: { view: HudView }) {
  const { view } = props;
  const [copied, setCopied] = useState(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(view.preserved);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  }

  return (
    <div className="hud-recovery" role="alertdialog" aria-label="Recognition failed">
      <div className="hud-recovery-head">
        <span className="hud-line">{view.message || "辨識失敗"}</span>
        {view.errorCode && <code className="hud-error">{view.errorCode}</code>}
      </div>
      {view.preserved && (
        <textarea className="hud-preserved" readOnly value={view.preserved} />
      )}
      <div className="hud-actions">
        {view.preserved && <button onClick={copy}>{copied ? "已複製" : "Copy"}</button>}
        {view.preserved && (
          <button onClick={() => retryInsertion(view.preserved)}>
            重試
          </button>
        )}
        <button className="hud-close" onClick={() => dismissHud()}>
          關閉
        </button>
      </div>
    </div>
  );
}

function StateGlyph(props: { state: HudState; levels: number[] }) {
  if (props.state === "recording") {
    return (
      <div className="hud-wave" aria-hidden>
        {props.levels.map((level, i) => (
          <span key={i} style={{ transform: `scaleY(${0.15 + level * 0.85})` }} />
        ))}
      </div>
    );
  }
  if (props.state === "recognizing" || props.state === "inserting") {
    return <div className="hud-spinner" aria-hidden />;
  }
  if (props.state === "success") {
    return <div className="hud-dot ok" aria-hidden />;
  }
  if (props.state === "cancelled" || props.state === "empty") {
    return <div className="hud-dot muted" aria-hidden />;
  }
  return <div className="hud-dot" aria-hidden />;
}

function label(state: HudState): string {
  switch (state) {
    case "recording":
      return "錄音中";
    case "recognizing":
      return "辨識中";
    case "inserting":
      return "插入中";
    case "success":
      return "完成";
    case "cancelled":
      return "已取消";
    case "empty":
      return "沒有偵測到語音";
    default:
      return "";
  }
}
