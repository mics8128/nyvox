import { useEffect, useRef, useState } from "react";
import type { HudState } from "../../lib/types";
import { useT, type Translate } from "../../i18n";
import { errorMessage, resultMessage } from "../../lib/errors";
import type { HudTheme, HudView } from "./types";

export const MiniTheme: HudTheme = {
  id: "mini",
  Pill,
  RecoveryCard,
};

// States in which the user is still capturing and can cancel.
const ACTIVE_CAPTURE: HudState[] = ["recording", "tail-finalizing", "recognizing"];
// Audio energy above this in the rolling buffer means dictation is still live,
// so the waveform (not the spinner) is the right indicator.
const LEVEL_ACTIVITY_THRESHOLD = 0.03;

function Pill(props: { view: HudView; onCancel: () => void }) {
  const { view, onCancel } = props;
  const t = useT();
  const isFinal = view.state === "success";
  // The recognized text is the hero: live partial while recognizing, the final
  // transcript on success.
  const text = isFinal ? view.finalText : view.partial;

  const textRef = useRef<HTMLDivElement>(null);
  const [clip, setClip] = useState<"left" | "right" | null>(null);

  useEffect(() => {
    const el = textRef.current;
    if (!el) return;
    const overflowing = el.scrollWidth > el.clientWidth + 1;
    if (isFinal) {
      // Final text reads from the start; fade the trailing (right) edge.
      el.scrollLeft = 0;
      setClip(overflowing ? "right" : null);
    } else {
      // Streaming: keep the tail (newest words) pinned right; fade the leading
      // (left) edge where older text is clipped.
      el.scrollLeft = el.scrollWidth;
      setClip(overflowing ? "left" : null);
    }
  }, [text, isFinal]);

  return (
    <div className={`hud-pill state-${view.state}`} role="status" aria-live="polite">
      <StateGlyph state={view.state} levels={view.levels} />
      {text ? (
        <div ref={textRef} className={`hud-preview${clip ? ` clip-${clip}` : ""}`}>
          {text}
        </div>
      ) : (
        <div className="hud-hint">{hint(view, t)}</div>
      )}
      {isFinal && view.message && (
        <span className="hud-status">{resultMessage(view.message, t)}</span>
      )}
      {ACTIVE_CAPTURE.includes(view.state) && (
        <button className="hud-cancel" onClick={onCancel} aria-label={t("hud.cancel")}>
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
  const t = useT();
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
    <div className="hud-recovery" role="alertdialog" aria-label={t("hud.recovery.failed")}>
      <div className="hud-recovery-head">
        <span className="hud-line">
          {view.message ? errorMessage(view.message, t) : t("hud.recovery.failed")}
        </span>
        {view.errorCode && <code className="hud-error">{view.errorCode}</code>}
      </div>
      {view.preserved && (
        <textarea className="hud-preserved" readOnly value={view.preserved} />
      )}
      <div className="hud-actions">
        {view.preserved && (
          <button onClick={copy}>{copied ? t("hud.recovery.copied") : t("hud.recovery.copy")}</button>
        )}
        {view.preserved && (
          <button onClick={() => onRetry(view.preserved)}>{t("hud.recovery.retry")}</button>
        )}
        <button className="hud-close" onClick={onClose}>
          {t("hud.recovery.close")}
        </button>
      </div>
    </div>
  );
}

function StateGlyph(props: { state: HudState; levels: number[] }) {
  const { state, levels } = props;
  const live = levels.some((l) => l > LEVEL_ACTIVITY_THRESHOLD);

  // Waveform whenever audio is flowing — this keeps the lively recording feel
  // even after the first delta flips the state to `recognizing` during live
  // dictation. Once audio stops (post-release, awaiting the server) it falls
  // through to the spinner.
  if (
    state === "recording" ||
    ((state === "recognizing" || state === "tail-finalizing") && live)
  ) {
    return (
      <div className="hud-wave" aria-hidden>
        {levels.map((level, i) => (
          <span key={i} style={{ transform: `scaleY(${0.15 + level * 0.85})` }} />
        ))}
      </div>
    );
  }
  if (
    state === "tail-finalizing" ||
    state === "recognizing" ||
    state === "inserting"
  ) {
    return <div className="hud-spinner" aria-hidden />;
  }
  if (state === "success") {
    return <div className="hud-dot ok" aria-hidden />;
  }
  if (state === "cancelled" || state === "empty") {
    return <div className="hud-dot muted" aria-hidden />;
  }
  return <div className="hud-dot" aria-hidden />;
}

// Faint neutral placeholder shown only while there is no transcript text yet.
function hint(view: HudView, t: Translate): string {
  switch (view.state) {
    case "recording":
      return t("hud.hint.recording");
    case "tail-finalizing":
      return t("hud.hint.tailFinalizing");
    case "recognizing":
      return t("hud.hint.recognizing");
    case "inserting":
      return t("hud.hint.inserting");
    case "success":
      return view.message ? resultMessage(view.message, t) : t("hud.hint.success");
    case "cancelled":
      return t("hud.hint.cancelled");
    case "empty":
      return t("hud.hint.empty");
    default:
      return "";
  }
}
