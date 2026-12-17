// The banner words every turn-banner spot says, read off one table so the board's
// fallbacks (Game.tsx) can never drift from the effects layer's own words
// (`fx/constants.ts`), which the cues read directly (R3910000). Call at render:
// `t()` looks the language up per call, so a locale switch still shows. The keys
// stay the same ones each caller used before.

import { FX_TEXT } from "../fx/constants.ts";
import { t } from "../i18n/i18n.ts";

/** What the turn banner speaks for: every branch of `bannerText` in Game.tsx. */
export type TurnBannerCause =
  | { kind: "autoEnded" }
  | { kind: "turnCutShort" }
  | { kind: "autopilot" }
  | { kind: "loopCapped" }
  | { kind: "started"; mine: boolean; extra: boolean };

/** The turn banner's words for a cause, translated (R3910000, R845 for extra turns). */
export function turnBannerWords(cause: TurnBannerCause): string {
  switch (cause.kind) {
    case "autoEnded":
      return t(FX_TEXT.autoEnded);
    case "turnCutShort":
      return t(FX_TEXT.turnCutShort);
    case "autopilot":
      return t(FX_TEXT.autopilot);
    case "loopCapped":
      return t(FX_TEXT.loopCapped);
    case "started":
      if (cause.extra) return t(cause.mine ? FX_TEXT.yourExtraTurn : FX_TEXT.opponentExtraTurn);
      return t(cause.mine ? FX_TEXT.yourTurn : FX_TEXT.opponentTurn);
  }
}
