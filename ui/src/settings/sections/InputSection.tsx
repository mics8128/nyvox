import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  cancelHotkeyCapture,
  resetHotkeyBinding,
  saveActivationMode,
  saveHotkeyBinding,
  startHotkeyCapture,
  validateHotkeyBinding,
} from "../../lib/api";
import type { HotkeyValidation, UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function InputSection(props: { settings: UiSettings; onSettingsChange?: (settings: UiSettings) => void }) {
  const { settings } = props;
  const browserCaptureEnabled = settings.hotkey_capture_strategy === "webview";
  const style = settings.hotkey_label_style;
  const [busy, setBusy] = useState(false);
  const [candidate, setCandidate] = useState<string | null>(null);
  const [validation, setValidation] = useState<HotkeyValidation | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [liveChord, setLiveChord] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const captureActiveRef = useRef(false);
  const pressedRef = useRef<Map<string, string>>(new Map());
  const seenRef = useRef<string[]>([]);
  const finishTimerRef = useRef<number | null>(null);

  const pending = candidate !== null;
  const canSave = pending && validation?.ok === true && !capturing;
  const recorderState = capturing ? "recording" : pending ? (validation?.ok ? "pending" : "invalid") : "idle";
  const activeLabel =
    settings.hotkey_binding_label || displayHotkeyLabel(settings.hotkey_binding || settings.hotkey, style);
  const fieldText = capturing
    ? liveChord || "按下要使用的快捷鍵…"
    : pending
      ? validation?.label ?? displayHotkeyLabel(candidate ?? "", style)
      : activeLabel;
  const tagText =
    recorderState === "recording"
      ? "錄製中 · Esc 取消"
      : recorderState === "pending"
        ? "待儲存"
        : recorderState === "invalid"
          ? "無法使用"
          : "點擊以重新錄製";

  async function changeMode(mode: "push-to-talk" | "toggle") {
    if (mode === settings.activation_mode || busy) return;
    setBusy(true);
    try {
      props.onSettingsChange?.(await saveActivationMode(mode));
    } finally {
      setBusy(false);
    }
  }

  // Validate a captured candidate at capture time (rules live in Rust), so the
  // reserved/unsupported reason shows before the user presses save.
  useEffect(() => {
    if (!candidate) {
      setValidation(null);
      return;
    }
    let cancelled = false;
    void validateHotkeyBinding(candidate)
      .then((result) => {
        if (cancelled) return;
        setValidation(result);
        setMessage(result.ok ? "已錄到，按儲存後套用" : result.error ?? "這組快捷鍵無法使用");
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [candidate]);

  // Native capture path streams the in-progress chord for live preview.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<{ chord: string }>("hotkey-capture-progress", (event) => {
      if (disposed || !captureActiveRef.current) return;
      setLiveChord(displayHotkeyLabel(event.payload.chord, style));
    }).then((cleanup) => {
      if (disposed) cleanup();
      else unlisten = cleanup;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [style]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<{ ok: boolean; binding?: string; error?: string }>(
      "hotkey-capture-result",
      (event) => {
        if (disposed || !captureActiveRef.current) {
          return;
        }
        setCapturing(false);
        captureActiveRef.current = false;
        pressedRef.current.clear();
        seenRef.current = [];
        setLiveChord("");
        if (event.payload.ok && event.payload.binding) {
          setCandidate(event.payload.binding);
        } else {
          setCandidate(null);
          setMessage(event.payload.error || "快捷鍵錄製失敗");
        }
      },
    ).then((cleanup) => {
      if (disposed) {
        cleanup();
      } else {
        unlisten = cleanup;
      }
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // WebView capture path: build the chord locally and preview it live.
  useEffect(() => {
    if (!capturing || !browserCaptureEnabled) {
      return;
    }

    function stopEvent(event: KeyboardEvent) {
      event.preventDefault();
      event.stopPropagation();
      event.stopImmediatePropagation();
    }

    function clearFinishTimer() {
      if (finishTimerRef.current !== null) {
        window.clearTimeout(finishTimerRef.current);
        finishTimerRef.current = null;
      }
    }

    // CapsLock is a toggle: the browser often never fires its keyup on physical
    // release, so completion is driven by the non-toggle keys — finish once a
    // real key has been seen and every non-CapsLock key is released.
    function nonCapsHeld(): number {
      let count = 0;
      pressedRef.current.forEach((token) => {
        if (token !== "CapsLock") count += 1;
      });
      return count;
    }

    function hasNonCapsSeen(): boolean {
      return seenRef.current.some((token) => token !== "CapsLock");
    }

    function readyToFinish(): boolean {
      return hasNonCapsSeen() && nonCapsHeld() === 0;
    }

    function previewLive() {
      const chord = normalizeBrowserBinding(seenRef.current.join("+"));
      setLiveChord(chord ? displayHotkeyLabel(chord, style) : "");
    }

    function finish(binding: string | null, error?: string) {
      clearFinishTimer();
      captureActiveRef.current = false;
      pressedRef.current.clear();
      seenRef.current = [];
      setCapturing(false);
      setLiveChord("");
      void cancelHotkeyCapture();
      if (binding) {
        setCandidate(normalizeBrowserBinding(binding));
      } else {
        setCandidate(null);
        setMessage(error ?? "已取消錄製");
      }
    }

    function scheduleFinish() {
      clearFinishTimer();
      finishTimerRef.current = window.setTimeout(() => {
        if (captureActiveRef.current && readyToFinish()) {
          finish(seenRef.current.join("+"));
        }
      }, 700);
    }

    function remember(token: string) {
      if (!seenRef.current.includes(token)) {
        seenRef.current = [...seenRef.current, token];
      }
    }

    function onKeyDown(event: KeyboardEvent) {
      if (!captureActiveRef.current) {
        return;
      }
      stopEvent(event);
      clearFinishTimer();
      const token = keyToken(event, { commandAsCmdOrCtrl: browserCaptureEnabled });
      if (!token) {
        return;
      }
      if (token === "Escape" && !hasNonCapsSeen()) {
        finish(null);
        return;
      }
      pressedRef.current.set(event.code || token, token);
      remember(token);
      previewLive();
    }

    function onKeyUp(event: KeyboardEvent) {
      if (!captureActiveRef.current) {
        return;
      }
      stopEvent(event);
      const token = keyToken(event, { commandAsCmdOrCtrl: browserCaptureEnabled });
      if (token) {
        remember(token);
        pressedRef.current.delete(event.code || token);
      }
      previewLive();
      if (readyToFinish()) {
        scheduleFinish();
      }
    }

    window.addEventListener("keydown", onKeyDown, { capture: true });
    window.addEventListener("keyup", onKeyUp, { capture: true });
    const timeout = window.setTimeout(() => {
      if (captureActiveRef.current) {
        finish(null, "沒有錄到按鍵");
      }
    }, 8000);
    return () => {
      clearFinishTimer();
      window.clearTimeout(timeout);
      window.removeEventListener("keydown", onKeyDown, { capture: true });
      window.removeEventListener("keyup", onKeyUp, { capture: true });
    };
  }, [capturing, browserCaptureEnabled, style]);

  async function startCapture() {
    pressedRef.current.clear();
    seenRef.current = [];
    setCandidate(null);
    setValidation(null);
    setLiveChord("");
    setMessage(null);
    try {
      await startHotkeyCapture();
      captureActiveRef.current = true;
      setCapturing(true);
    } catch (error) {
      captureActiveRef.current = false;
      setCapturing(false);
      setMessage(error instanceof Error ? error.message : String(error));
    }
  }

  function stopCapture() {
    captureActiveRef.current = false;
    pressedRef.current.clear();
    seenRef.current = [];
    setCapturing(false);
    setLiveChord("");
    void cancelHotkeyCapture();
    setMessage("已取消錄製");
  }

  function onRecorderClick() {
    if (busy) return;
    if (capturing) {
      stopCapture();
    } else {
      void startCapture();
    }
  }

  // macOS bare right-side modifiers cannot be recorded in the WebView (it maps
  // both Command keys to one token), so they are offered as direct presets.
  function pickPreset(token: string) {
    if (busy || capturing) return;
    setLiveChord("");
    setMessage(null);
    setCandidate(token);
  }

  function discard() {
    setCandidate(null);
    setValidation(null);
    setLiveChord("");
    setMessage(null);
  }

  async function save() {
    if (!candidate || !canSave) {
      return;
    }
    setBusy(true);
    setMessage(null);
    try {
      const updated = await saveHotkeyBinding(candidate);
      props.onSettingsChange?.(updated);
      setCandidate(null);
      setValidation(null);
      setMessage("已儲存");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  async function reset() {
    if (capturing) return;
    setBusy(true);
    setMessage(null);
    try {
      const updated = await resetHotkeyBinding();
      props.onSettingsChange?.(updated);
      setCandidate(null);
      setValidation(null);
      setMessage("已重設為預設快捷鍵");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  const messageInvalid = recorderState === "invalid" || (validation !== null && !validation.ok);

  return (
    <Section title="Input" description="啟動語音輸入的快捷鍵與擷取設定。">
      <Card title="Hotkey">
        <Field label="Activation mode" hint="按住說話，或按一下開始／停止。">
          <select
            value={settings.activation_mode}
            disabled={busy}
            onChange={(e) => changeMode(e.currentTarget.value as "push-to-talk" | "toggle")}
          >
            <option value="push-to-talk">push-to-talk</option>
            <option value="toggle">toggle</option>
          </select>
        </Field>

        <Field label="Activation binding" hint="點擊欄位後按下快捷鍵，Esc 取消。">
          <button
            type="button"
            className={`hotkey-recorder is-${recorderState}`}
            onClick={onRecorderClick}
            disabled={busy}
            aria-pressed={capturing}
          >
            <code>{fieldText}</code>
            <span className="hotkey-recorder-tag">{tagText}</span>
          </button>
        </Field>

        {style === "macos" && !capturing && !pending && (
          <Field label="Quick pick" hint="單一右側修飾鍵，最適合按住說話。">
            <div className="hotkey-presets">
              {(["RSuper", "RAlt", "RControl"] as const).map((token) => (
                <button key={token} type="button" onClick={() => pickPreset(token)} disabled={busy}>
                  {displayHotkeyLabel(token, style)}
                </button>
              ))}
            </div>
          </Field>
        )}

        <div className="section-toolbar">
          {pending ? (
            <>
              <button className="primary" onClick={save} disabled={!canSave || busy}>
                儲存
              </button>
              <button onClick={discard} disabled={busy}>
                {validation?.ok ? "放棄" : "重新錄製"}
              </button>
            </>
          ) : (
            !capturing && (
              <button onClick={reset} disabled={busy}>
                重設為預設
              </button>
            )
          )}
        </div>

        {message && <p className={messageInvalid ? "field-error" : "muted"}>{message}</p>}

        <details className="hotkey-rules">
          <summary>可用按鍵規則</summary>
          <ul>
            {style === "macos" ? (
              <>
                <li>可用：含 Cmd／Ctrl／Option／Shift 的組合鍵（如 Cmd+Shift+Space），或單一 右 Cmd／右 Option／右 Ctrl。</li>
                <li>不可：單一鍵、Shift+字母、CapsLock、Esc。</li>
              </>
            ) : (
              <>
                <li>可用：含 Ctrl／Alt／Shift 的組合鍵，或 右 Ctrl／右 Alt、CapsLock+鍵、F13–F24。</li>
                <li>不可：單一鍵、Shift+字母、Esc、Win 鍵、Alt+F4／Tab。</li>
              </>
            )}
          </ul>
        </details>
      </Card>

      <Card title="Capture">
        <Field label="Max duration">60s</Field>
        <Field label="VAD silence" hint="無聲自動中斷並辨識的判定時間。">
          700ms
        </Field>
        <Field label="Microphone device" hint="目前使用系統預設麥克風。">
          system default
        </Field>
      </Card>
    </Section>
  );
}

function normalizeBrowserBinding(binding: string): string {
  const parts = binding.split("+");
  if (parts.length <= 1) {
    return binding;
  }
  return parts.map(genericModifierToken).join("+");
}

function displayHotkeyLabel(binding: string, style: string): string {
  return binding
    .split("+")
    .map((part) => displayHotkeyPart(part.trim(), style))
    .join("+");
}

function displayHotkeyPart(part: string, style: string): string {
  if (style === "macos") {
    switch (part) {
      case "CmdOrCtrl":
      case "Super":
        return "Command";
      case "LSuper":
        return "左 Command";
      case "RSuper":
        return "右 Command";
      case "Alt":
        return "Option";
      case "LAlt":
        return "左 Option";
      case "RAlt":
        return "右 Option";
      case "Control":
        return "Control";
      case "LControl":
        return "左 Control";
      case "RControl":
        return "右 Control";
      case "Shift":
        return "Shift";
      case "LShift":
        return "左 Shift";
      case "RShift":
        return "右 Shift";
    }
  }
  if (style === "windows") {
    switch (part) {
      case "CmdOrCtrl":
      case "Control":
      case "LControl":
        return "Ctrl";
      case "RControl":
        return "右 Ctrl";
      case "Super":
      case "LSuper":
      case "RSuper":
        return "Win";
    }
  }
  switch (part) {
    case "Control":
      return "Ctrl";
    case "LControl":
      return "Left Ctrl";
    case "RControl":
      return "Right Ctrl";
    case "LShift":
      return "Left Shift";
    case "RShift":
      return "Right Shift";
    case "LAlt":
      return "Left Alt";
    case "RAlt":
      return "Right Alt";
    case "LSuper":
      return "Left Win";
    case "RSuper":
      return "Right Win";
    case "AppsKey":
      return "Menu";
    case "Media_Play_Pause":
      return "Play/Pause";
    case "Media_Stop":
      return "Stop";
    case "Media_Next":
      return "Next Track";
    case "Media_Prev":
      return "Previous Track";
    case "Volume_Mute":
      return "Mute";
    case "Volume_Up":
      return "Volume Up";
    case "Volume_Down":
      return "Volume Down";
    default:
      return part;
  }
}

function genericModifierToken(token: string): string {
  switch (token) {
    case "LControl":
    case "RControl":
      return "Control";
    case "LShift":
    case "RShift":
      return "Shift";
    case "LAlt":
    case "RAlt":
      return "Alt";
    case "LSuper":
    case "RSuper":
      return "CmdOrCtrl";
    default:
      return token;
  }
}

function keyToken(event: KeyboardEvent, options: { commandAsCmdOrCtrl: boolean }): string | null {
  switch (event.code) {
    case "ControlLeft":
      return "LControl";
    case "ControlRight":
      return "RControl";
    case "ShiftLeft":
      return "LShift";
    case "ShiftRight":
      return "RShift";
    case "AltLeft":
      return "LAlt";
    case "AltRight":
      return "RAlt";
    // Keep the Command side here; a single bare modifier stays side-specific
    // (e.g. right Command), while chords are normalized to generic in
    // normalizeBrowserBinding so they route through the standard backend.
    case "MetaLeft":
      return options.commandAsCmdOrCtrl ? "LSuper" : null;
    case "MetaRight":
      return options.commandAsCmdOrCtrl ? "RSuper" : null;
    case "Space":
      return "Space";
    case "Escape":
      return "Escape";
    case "CapsLock":
      return "CapsLock";
    case "Tab":
      return "Tab";
    case "Enter":
      return "Enter";
    case "Backspace":
      return "Backspace";
    case "Delete":
      return "Delete";
    case "Insert":
      return "Insert";
    case "Home":
      return "Home";
    case "End":
      return "End";
    case "PageUp":
      return "PageUp";
    case "PageDown":
      return "PageDown";
    case "ArrowUp":
      return "Up";
    case "ArrowDown":
      return "Down";
    case "ArrowLeft":
      return "Left";
    case "ArrowRight":
      return "Right";
    case "ContextMenu":
      return "AppsKey";
  }
  if (/^Key[A-Z]$/.test(event.code)) {
    return event.code.slice(3);
  }
  if (/^Digit[0-9]$/.test(event.code)) {
    return event.code.slice(5);
  }
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.code)) {
    return event.code;
  }
  switch (event.key) {
    case "MediaPlayPause":
      return "Media_Play_Pause";
    case "MediaStop":
      return "Media_Stop";
    case "MediaTrackNext":
      return "Media_Next";
    case "MediaTrackPrevious":
      return "Media_Prev";
    case "AudioVolumeMute":
      return "Volume_Mute";
    case "AudioVolumeUp":
      return "Volume_Up";
    case "AudioVolumeDown":
      return "Volume_Down";
  }
  return null;
}
