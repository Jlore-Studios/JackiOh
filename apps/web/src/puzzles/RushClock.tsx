// A Rush's time left (#8361): counted from the server's deadline on the server's clock, never from a local start.

import type { ReactElement } from "react";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { useVisibleNow } from "../game/visibleNow.ts";
import { t } from "../i18n/i18n.ts";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";

/** Whole seconds left until `until`, both on the server's clock. */
export function secondsLeft(until: number, serverNow: number): number {
  return Math.max(0, Math.ceil((until - serverNow) / MS_PER_SECOND));
}

export function RushClock({ deadline, skew }: { deadline: number; skew: number }): ReactElement {
  const now = useVisibleNow(RUSH_TICK_MS) + skew;
  return (
    <span className="puzzle-clock" data-testid={puzzlesTestid.rushClock} data-urgent={deadline - now <= RUSH_URGENT_MS ? "true" : "false"} role="timer">
      <span className="puzzle-clock__label">{t("Time left")}</span> <strong className="puzzle-clock__value">{minuteSecondText(secondsLeft(deadline, now))}</strong>
    </span>
  );
}
