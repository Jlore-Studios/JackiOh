// B24 (DR9, DR14 part E, #2706): the run's time played, kept total plus running session, so a run
// picked up later is not timed by the calendar (R3502000).

import type { ReactElement } from "react";

import { useVisibleNow } from "../../game/visibleNow.ts";
import { t } from "../../i18n/i18n.ts";
import { playedMs } from "../store.ts";
import { formatElapsedTime } from "../elapsed.ts";
import { FIGHT_TIMER_TICK_MS } from "./config.ts";
import { fightTestid } from "./testids.ts";
import "./fight.css";

/** Floored whole seconds, never below zero: M:SS below the hour, H:MM:SS past it. */
export function formatRunTime(elapsedMs: number): string {
  return formatElapsedTime(elapsedMs);
}

/** R3502000: `resumedAt` in `Date.now()` terms, null while paused; a run with no time kept reads 0:00. */
export function RunTimer({ elapsedMs, resumedAt }: { elapsedMs: number | null; resumedAt: number | null }): ReactElement {
  // The run's clock stops while the page is hidden (`store.ts`), so a hidden tick would draw the same.
  const now = useVisibleNow(FIGHT_TIMER_TICK_MS);
  return (
    <span className="run-timer" data-testid={fightTestid.timer}>
      <span className="run-timer__label">{t("Run time")}</span>{" "}
      <span className="run-timer__value">{formatRunTime(elapsedMs === null ? 0 : playedMs(elapsedMs, resumedAt, now))}</span>
    </span>
  );
}
