// A Rush's time left (#8361): counted from the server's deadline on the server's clock, never from a local start.
// R439, R506: its last 30 seconds beat like the match clock's, and R6125000 buzzes once (rule 7:
// presentation only; the deadline still comes from the server).

import type { ReactElement } from "react";

import { useTurnClockAlarm } from "../audio/index.ts";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { useVisibleNow } from "../game/visibleNow.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";
import { t } from "../i18n/i18n.ts";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";

/** Whole seconds left until `until`, both on the server's clock. */
export function secondsLeft(until: number, serverNow: number): number {
  return Math.max(0, Math.ceil((until - serverNow) / MS_PER_SECOND));
}

export function RushClock({ deadline, skew }: { deadline: number; skew: number }): ReactElement {
  const now = useVisibleNow(RUSH_TICK_MS) + skew;
  // A Rush run is always the viewer's own stake, so `own` is unconditional.
  const left = Math.max(0, deadline - now);
  // The page repaints at most once a second while hidden (R506), so the hook schedules on the
  // hidden-tab lookahead then; under jsdom `document` is undefined and the page reads as visible.
  const hidden = typeof document === "undefined" ? false : document.visibilityState === "hidden";
  useTurnClockAlarm(left, true, hidden);
  useRopeBuzz(left, true);
  return (
    <span className="puzzle-clock" data-testid={puzzlesTestid.rushClock} data-urgent={deadline - now <= RUSH_URGENT_MS ? "true" : "false"} role="timer">
      <span className="puzzle-clock__label">{t("Time left")}</span> <strong className="puzzle-clock__value">{minuteSecondText(secondsLeft(deadline, now))}</strong>
    </span>
  );
}
