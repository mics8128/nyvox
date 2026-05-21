import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  cancelHotkeyCapture,
  resetHotkeyBinding,
  saveActivationMode,
  saveHotkeyBinding,
  startHotkeyCapture,
} from "../../lib/api";
import type { UiSettings } from "../../lib/types";
import { Card, Field, Section } from "../components";

export function InputSection(props: { settings: UiSettings; onSettingsChange?: (settings: UiSettings) => void }) {
  const { settings } = props;
  const browserCaptureEnabled = settings.hotkey_capture_strategy === "webview";
  const [busy, setBusy] = useState(false);
  const [candidate, setCandidate] = useState<string | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const captureActiveRef = useRef(false);
  const pressedRef = useRef<Map<string, string>>(new Map());
  const seenRef = useRef<string[]>([]);
  const finishTimerRef = useRef<number | null>(null);
  const shownBinding = candidate
    ? displayHotkeyLabel(candidate, settings.hotkey_label_style)
    : settings.hotkey_binding_label || displayHotkeyLabel(settings.hotkey_binding || settings.hotkey, settings.hotkey_label_style);

  async function changeMode(mode: "push-to-talk" | "toggle") {
    if (mode === settings.activation_mode || busy) return;
    setBusy(true);
    try {
      props.onSettingsChange?.(await saveActivationMode(mode));
    } finally {
      setBusy(false);
    }
  }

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
        if (event.payload.ok && event.payload.binding) {
          setCandidate(event.payload.binding);
          setMessage("已捕捉，按儲存後才會套用");
        } else {
          setMessage(event.payload.error || "熱鍵捕捉失敗");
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

    function finish(binding: string | null, error?: string) {
      clearFinishTimer();
      captureActiveRef.current = false;
      pressedRef.current.clear();
      seenRef.current = [];
      setCapturing(false);
      void cancelHotkeyCapture();
      if (binding) {
        setCandidate(normalizeBrowserBinding(binding));
        setMessage("已捕捉，按儲存後才會套用");
      } else {
        setMessage(error ?? "已取消熱鍵捕捉");
      }
    }

    function scheduleFinish() {
      clearFinishTimer();
      finishTimerRef.current = window.setTimeout(() => {
        if (captureActiveRef.current && seenRef.current.length > 0 && pressedRef.current.size === 0) {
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
      if (token === "Escape" && seenRef.current.length === 0) {
        finish(null);
        return;
      }
      pressedRef.current.set(event.code || token, token);
      remember(token);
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
      if (seenRef.current.length > 0 && pressedRef.current.size === 0) {
        scheduleFinish();
      }
    }

    window.addEventListener("keydown", onKeyDown, { capture: true });
    window.addEventListener("keyup", onKeyUp, { capture: true });
    const timeout = window.setTimeout(() => {
      if (captureActiveRef.current) {
        finish(null, "沒有捕捉到按鍵");
      }
    }, 8000);
    return () => {
      clearFinishTimer();
      window.clearTimeout(timeout);
      window.removeEventListener("keydown", onKeyDown, { capture: true });
      window.removeEventListener("keyup", onKeyUp, { capture: true });
    };
  }, [capturing, browserCaptureEnabled]);

  async function save() {
    if (!candidate) {
      return;
    }
    setMessage(null);
    try {
      const updated = await saveHotkeyBinding(candidate);
      props.onSettingsChange?.(updated);
      setCandidate(null);
      setMessage("已儲存");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    }
  }

  async function reset() {
    setMessage(null);
    try {
      const updated = await resetHotkeyBinding();
      props.onSettingsChange?.(updated);
      setCandidate(null);
      setMessage("已重設");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    }
  }

  async function captureNative() {
    pressedRef.current.clear();
    seenRef.current = [];
    setCandidate(null);
    setMessage("正在啟動熱鍵捕捉");
    try {
      await startHotkeyCapture();
      captureActiveRef.current = true;
      setCapturing(true);
      setMessage("按下要捕捉的實體按鍵");
    } catch (error) {
      captureActiveRef.current = false;
      setCapturing(false);
      setMessage(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <Section
      title="Input"
      description="檢視啟動熱鍵與音訊擷取相關設定。"
    >
      <Card title="Hotkey">
        <Field label="Activation mode" hint="按住說話（push-to-talk）或按一下開始、再按停止（toggle）。">
          <select
            value={settings.activation_mode}
            disabled={busy}
            onChange={(e) => changeMode(e.currentTarget.value as "push-to-talk" | "toggle")}
          >
            <option value="push-to-talk">push-to-talk</option>
            <option value="toggle">toggle</option>
          </select>
        </Field>
        <Field label="Active binding" hint="啟動語音輸入的快捷鍵組。">
          <code>{settings.hotkey_binding_label || settings.hotkey}</code>
        </Field>
        <Field label="Backend preference">
          <code>{settings.hotkey_backend_preference}</code>
        </Field>
        <Field label="Candidate">
          <div className={candidate ? "hotkey-candidate is-pending" : "hotkey-candidate"}>
            <code>{shownBinding}</code>
            {candidate && <span>pending</span>}
          </div>
        </Field>
        <div className="section-toolbar">
          <button onClick={captureNative} disabled={capturing}>
            {capturing ? "捕捉中" : "捕捉新熱鍵"}
          </button>
          <button className="primary" onClick={save} disabled={!candidate || capturing}>
            儲存候選
          </button>
          <button onClick={() => setCandidate(null)} disabled={!candidate || capturing}>
            放棄候選
          </button>
          <button onClick={reset}>重設</button>
        </div>
        {message && <p className="muted">{message}</p>}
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
      case "LSuper":
      case "RSuper":
        return "Command";
      case "Alt":
      case "LAlt":
      case "RAlt":
        return "Option";
    }
  }
  if (style === "windows") {
    switch (part) {
      case "CmdOrCtrl":
      case "Control":
      case "LControl":
      case "RControl":
        return "Ctrl";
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
    case "MetaLeft":
    case "MetaRight":
      return options.commandAsCmdOrCtrl ? "CmdOrCtrl" : null;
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
