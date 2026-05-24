import { useEffect, useRef, useState } from "react";
import {
  cancelHotkeyCapture,
  resetHotkeyBinding,
  saveActivationMode,
  saveHotkeyBinding,
  saveVadBackend,
  startHotkeyCapture,
  validateHotkeyBinding,
} from "../../lib/api";
import type { HotkeyValidation, UiSettings } from "../../lib/types";
import { Button, Card, Section, Select, SelectItem, SettingRow } from "../components";
import { FOCUS_IDS } from "../registry";
import { useT, type Translate } from "../../i18n";
import { errorMessageFrom } from "../../lib/errors";

export function InputSection(props: { settings: UiSettings; onSettingsChange?: (settings: UiSettings) => void }) {
  const { settings } = props;
  const t = useT();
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
    settings.hotkey_binding_label || displayHotkeyLabel(settings.hotkey_binding || settings.hotkey, style, t);
  const fieldText = capturing
    ? liveChord || t("input.recorder.pressKeys")
    : pending
      ? validation?.label ?? displayHotkeyLabel(candidate ?? "", style, t)
      : activeLabel;
  const tagText =
    recorderState === "recording"
      ? t("input.recorder.recording")
      : recorderState === "pending"
        ? t("input.recorder.pending")
        : recorderState === "invalid"
          ? t("input.recorder.invalid")
          : t("input.recorder.idle");

  async function changeMode(mode: "push-to-talk" | "toggle") {
    if (mode === settings.activation_mode || busy) return;
    setBusy(true);
    try {
      props.onSettingsChange?.(await saveActivationMode(mode));
    } finally {
      setBusy(false);
    }
  }

  async function changeVadBackend(backend: string) {
    if (backend === settings.vad_backend || busy) return;
    setBusy(true);
    try {
      props.onSettingsChange?.(await saveVadBackend(backend));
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
        setMessage(
          result.ok
            ? t("input.message.captured")
            : result.error
              ? errorMessageFrom(result.error, t)
              : t("input.message.invalid"),
        );
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [candidate, t]);

  // Build the chord locally and preview it live.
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

    function readyToFinish(): boolean {
      return seenRef.current.length > 0 && pressedRef.current.size === 0;
    }

    function previewLive() {
      const chord = normalizeBrowserBinding(seenRef.current.join("+"));
      setLiveChord(chord ? displayHotkeyLabel(chord, style, t) : "");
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
        setMessage(error ?? t("input.message.cancelled"));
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
      const token = keyToken(event, {
        commandAsCmdOrCtrl: browserCaptureEnabled,
        allowRightSuper: style === "macos",
      });
      if (!token) {
        return;
      }
      if (token === "Escape" && seenRef.current.length === 0) {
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
      const token = keyToken(event, {
        commandAsCmdOrCtrl: browserCaptureEnabled,
        allowRightSuper: style === "macos",
      });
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
        finish(null, t("input.message.noCapture"));
      }
    }, 8000);
    return () => {
      clearFinishTimer();
      window.clearTimeout(timeout);
      window.removeEventListener("keydown", onKeyDown, { capture: true });
      window.removeEventListener("keyup", onKeyUp, { capture: true });
    };
  }, [capturing, browserCaptureEnabled, style, t]);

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
      setMessage(errorMessageFrom(error, t));
    }
  }

  function stopCapture() {
    captureActiveRef.current = false;
    pressedRef.current.clear();
    seenRef.current = [];
    setCapturing(false);
    setLiveChord("");
    void cancelHotkeyCapture();
    setMessage(t("input.message.cancelled"));
  }

  function onRecorderClick() {
    if (busy) return;
    if (capturing) {
      stopCapture();
    } else {
      void startCapture();
    }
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
      setMessage(t("input.message.saved"));
    } catch (error) {
      setMessage(errorMessageFrom(error, t));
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
      setMessage(t("input.message.resetDone"));
    } catch (error) {
      setMessage(errorMessageFrom(error, t));
    } finally {
      setBusy(false);
    }
  }

  const messageInvalid = recorderState === "invalid" || (validation !== null && !validation.ok);

  return (
    <Section title={t("input.section.title")} description={t("input.section.desc")}>
      <Card title={t("input.hotkey.title")}>
        <SettingRow
          label={t("input.activationMode.label")}
          hint={t("input.activationMode.hint")}
          htmlFor={FOCUS_IDS.activationMode}
          control={
            <div className="w-96 max-[520px]:w-full">
              <Select
                id={FOCUS_IDS.activationMode}
                value={settings.activation_mode}
                disabled={busy}
                aria-label={t("input.activationMode.label")}
                onValueChange={(v) => changeMode(v as "push-to-talk" | "toggle")}
              >
                <SelectItem value="push-to-talk">{t("input.activationMode.ptt")}</SelectItem>
                <SelectItem value="toggle">{t("input.activationMode.toggle")}</SelectItem>
              </Select>
            </div>
          }
        />

        <SettingRow
          label={t("input.binding.label")}
          hint={t("input.binding.hint")}
          htmlFor={FOCUS_IDS.hotkeyBinding}
          control={
            <div className="flex flex-col gap-2 w-96 max-[520px]:w-full">
              <button
                type="button"
                id={FOCUS_IDS.hotkeyBinding}
                className={`hotkey-recorder is-${recorderState}`}
                onClick={onRecorderClick}
                disabled={busy}
                aria-pressed={capturing}
              >
                <code>{fieldText}</code>
                <span className="hotkey-recorder-tag">{tagText}</span>
              </button>

              <div className="flex items-center gap-2 min-h-[38px]">
                {pending ? (
                  <>
                    <Button onClick={save} disabled={!canSave || busy}>
                      {t("input.save")}
                    </Button>
                    <Button variant="ghost" onClick={discard} disabled={busy}>
                      {validation?.ok ? t("input.discard") : t("input.recordAgain")}
                    </Button>
                  </>
                ) : capturing ? (
                  <Button variant="ghost" onClick={stopCapture} disabled={busy}>
                    {t("input.discard")}
                  </Button>
                ) : (
                  <Button variant="ghost" onClick={reset} disabled={busy}>
                    {t("input.resetDefault")}
                  </Button>
                )}
              </div>

              <p className={`m-0 text-xs min-h-[16px] ${messageInvalid ? "text-bad font-medium" : "text-text-faint"}`}>
                {message || "\u00A0"}
              </p>
            </div>
          }
        />

        <div className="mt-2 pt-3 border-t border-border/30">
          <details className="hotkey-rules">
            <summary>{t("input.rules.summary")}</summary>
            <ul>
              {style === "macos" ? (
                <>
                  <li>{t("input.rules.macos.allowed")}</li>
                  <li>{t("input.rules.macos.disallowed")}</li>
                </>
              ) : (
                <>
                  <li>{t("input.rules.windows.allowed")}</li>
                  <li>{t("input.rules.windows.disallowed")}</li>
                </>
              )}
            </ul>
          </details>
        </div>
      </Card>

      {settings.developer_mode && (
        <Card title={t("input.capture.title")}>
          <SettingRow
            label={t("input.capture.maxDuration.label")}
            control={<span className="text-sm text-text">60s</span>}
          />
          <SettingRow
            label={t("input.capture.vad.label")}
            hint={t("input.capture.vad.hint")}
            control={
              <div className="w-96 max-[520px]:w-full">
                <Select
                  value={settings.vad_backend}
                  disabled={busy}
                  aria-label={t("input.capture.vad.label")}
                  onValueChange={changeVadBackend}
                >
                  <SelectItem value="energy">{t("input.capture.vad.energy")}</SelectItem>
                  <SelectItem value="webrtc-relaxed">{t("input.capture.vad.webrtcRelaxed")}</SelectItem>
                  <SelectItem value="webrtc-normal">{t("input.capture.vad.webrtcNormal")}</SelectItem>
                  <SelectItem value="webrtc-aggressive">{t("input.capture.vad.webrtcAggressive")}</SelectItem>
                </Select>
              </div>
            }
          />
          <SettingRow
            label={t("input.capture.mic.label")}
            hint={t("input.capture.mic.hint")}
            control={<span className="text-sm text-text-muted">{t("input.capture.mic.value")}</span>}
          />
        </Card>
      )}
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

function displayHotkeyLabel(binding: string, style: string, t: Translate): string {
  return binding
    .split("+")
    .map((part) => displayHotkeyPart(part.trim(), style, t))
    .join("+");
}

function displayHotkeyPart(part: string, style: string, t: Translate): string {
  if (style === "macos") {
    switch (part) {
      case "CmdOrCtrl":
      case "Super":
        return t("hotkey.mod.command");
      case "LSuper":
        return t("hotkey.mod.leftCommand");
      case "RSuper":
        return t("hotkey.mod.rightCommand");
      case "Alt":
        return t("hotkey.mod.option");
      case "LAlt":
        return t("hotkey.mod.leftOption");
      case "RAlt":
        return t("hotkey.mod.rightOption");
      case "Control":
        return t("hotkey.mod.control");
      case "LControl":
        return t("hotkey.mod.leftControl");
      case "RControl":
        return t("hotkey.mod.rightControl");
      case "Shift":
        return t("hotkey.mod.shift");
      case "LShift":
        return t("hotkey.mod.leftShift");
      case "RShift":
        return t("hotkey.mod.rightShift");
    }
  }
  if (style === "windows") {
    switch (part) {
      case "CmdOrCtrl":
      case "Control":
      case "LControl":
        return t("hotkey.mod.ctrl");
      case "RControl":
        return t("hotkey.mod.rightCtrl");
      case "Super":
      case "LSuper":
      case "RSuper":
        return t("hotkey.mod.win");
    }
  }
  switch (part) {
    case "Control":
      return t("hotkey.mod.ctrl");
    case "LControl":
      return t("hotkey.mod.leftCtrl");
    case "RControl":
      return t("hotkey.mod.rightCtrl");
    case "LShift":
      return t("hotkey.mod.leftShift");
    case "RShift":
      return t("hotkey.mod.rightShift");
    case "LAlt":
      return t("hotkey.mod.leftAlt");
    case "RAlt":
      return t("hotkey.mod.rightAlt");
    case "LSuper":
      return t("hotkey.mod.leftWin");
    case "RSuper":
      return t("hotkey.mod.win");
    case "AppsKey":
      return t("hotkey.mod.menu");
    case "Media_Play_Pause":
      return t("hotkey.mod.playPause");
    case "Media_Stop":
      return t("hotkey.mod.stop");
    case "Media_Next":
      return t("hotkey.mod.nextTrack");
    case "Media_Prev":
      return t("hotkey.mod.prevTrack");
    case "Volume_Mute":
      return t("hotkey.mod.mute");
    case "Volume_Up":
      return t("hotkey.mod.volumeUp");
    case "Volume_Down":
      return t("hotkey.mod.volumeDown");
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

function keyToken(
  event: KeyboardEvent,
  options: { commandAsCmdOrCtrl: boolean; allowRightSuper: boolean },
): string | null {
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
      return options.commandAsCmdOrCtrl && options.allowRightSuper ? "RSuper" : null;
    case "Space":
      return "Space";
    case "Escape":
      return "Escape";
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
