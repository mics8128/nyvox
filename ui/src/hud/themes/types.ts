import type { ComponentType } from "react";
import type { HudState } from "../../lib/types";

export type HudView = {
  state: HudState;
  partial: string;
  finalText: string;
  preserved: string;
  errorCode: string | null;
  message: string | null;
  endpointHost: string | null;
  levels: number[];
};

export type HudTheme = {
  id: string;
  Pill: ComponentType<{
    view: HudView;
    onCancel: () => void;
  }>;
  RecoveryCard: ComponentType<{
    view: HudView;
    onCopy: () => Promise<void> | void;
    onRetry: (text: string) => void;
    onClose: () => void;
  }>;
};
