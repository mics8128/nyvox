import { useState } from "react";
import type { HudState } from "../../lib/types";
import type { HudTheme, HudView } from "./types";

export const MiniTheme: HudTheme = {
  id: "mini",
  Pill,
  RecoveryCard,
};

function Pill(props: { view: HudView; onCancel: () => void }) {
  const { view, onCancel } = props;
  return (
    <div className={`hud-pill state-${view.state}`} role="status" aria-live="polite">
      <StateGlyph state={view.state} levels={view.levels} />
      <div className="hud-text">
        <div className="hud-line">
          {view.state === "success" ? (view.message || "完成") : label(view.state)}
        </div>
        {(view.state === "tail-finalizing" || view.state === "recognizing") && (
          <div className="hud-partial">
            {view.partial || (view.state === "tail-finalizing" ? "收尾中…" : "辨識中…")}
          </div>
        )}
        {view.state === "success" && view.finalText && (
          <div className="hud-final">{view.finalText}</div>
        )}
        {view.endpointHost && view.state !== "success" && (
          <div className="hud-host">{view.endpointHost}</div>
        )}
      </div>
      {(view.state === "recording" ||
        view.state === "tail-finalizing" ||
        view.state === "recognizing") && (
        <button className="hud-cancel" onClick={onCancel} aria-label="Cancel">
          x
        </button>
      )}
    </div>
  );
}

function RecoveryCard(props: {
  view: HudView;
  onCopy: () => Promise<void> | void;
  onRetry: (text: string) => void;
  onClose: () => void;
}) {
  const { view, onCopy, onRetry, onClose } = props;
  const [copied, setCopied] = useState(false);

  async function copy() {
    try {
      await onCopy();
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
          <button onClick={() => onRetry(view.preserved)}>
            重試
          </button>
        )}
        <button className="hud-close" onClick={onClose}>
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
  if (
    props.state === "tail-finalizing" ||
    props.state === "recognizing" ||
    props.state === "inserting"
  ) {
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
    case "tail-finalizing":
      return "收尾中";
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
