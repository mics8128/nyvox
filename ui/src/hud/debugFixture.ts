import type { SessionEventPayload } from "../lib/types";

// DEV-only. Drives the HUD through a representative session so the visual
// states can be inspected without a running capture pipeline. Never imported
// in production (see HudRoot dynamic import gated by import.meta.env.DEV).
export function startDebugFixture(
  emit: (payload: SessionEventPayload) => void,
): () => void {
  let seq = 0;
  const host = "api.openai.com";
  const next = (p: Partial<SessionEventPayload>): SessionEventPayload => ({
    sequence: seq++,
    kind: "state-transition",
    hud_state: "recording",
    endpoint_host: host,
    ...p,
  });

  const timers: number[] = [];
  const at = (ms: number, p: Partial<SessionEventPayload>) =>
    timers.push(window.setTimeout(() => emit(next(p)), ms));

  // recording + audio levels
  at(0, { kind: "state-transition", hud_state: "recording" });
  for (let i = 1; i <= 16; i++) {
    at(i * 120, {
      kind: "audio-level",
      hud_state: "recording",
      normalized_level: Math.abs(Math.sin(i / 2)),
    });
  }
  // recognizing + partials
  at(2100, { kind: "state-transition", hud_state: "recognizing" });
  at(2400, { kind: "partial-transcript", hud_state: "recognizing", text: "今天的" });
  at(2700, { kind: "partial-transcript", hud_state: "recognizing", text: "今天的天氣" });
  at(3000, { kind: "partial-transcript", hud_state: "recognizing", text: "今天的天氣很好" });
  // inserting -> failure recovery
  at(3400, { kind: "state-transition", hud_state: "inserting" });
  at(3900, {
    kind: "preserved-text",
    hud_state: "failed-with-text",
    text: "今天的天氣很好",
    error_code: "InsertionTargetLost",
  });

  return () => timers.forEach((t) => window.clearTimeout(t));
}
