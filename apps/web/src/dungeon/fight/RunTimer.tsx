// B24 (DR9, DR14 part E, #2706): the run's time on screen during a fight: the time played, the kept total
// (`Dungeon.elapsedMs`) plus the session now running (`Dungeon.resumedAt`), so it goes on from fight to fight
// and over a reload, and a run left and picked up later is not timed by the calendar (R3502000).

import { useEffect, useState, type ReactElement } from "react";

import { t } from "../../i18n/i18n.ts";
import { playedMs } from "../store.ts";
import { formatElapsedTime } from "../elapsed.ts";
import { FIGHT_TIMER_TICK_MS } from "./config.ts";
import { fightTestid } from "./testids.ts";
import "./fight.css";

/** `elapsedMs` as whole seconds, floored and never below zero: "0:00", "1:05", "1:02:05" — M:SS below the hour, H:MM:SS past it. */
export function formatRunTime(elapsedMs: number): string {
  return formatElapsedTime(elapsedMs);
}

/**
 * The run's time played (R3502000): `elapsedMs` kept as of `resumedAt` (`Date.now()` terms) plus the session since,
 * a paused run (`resumedAt` null) holding the total; a run with no time kept reads 0:00.
 */
export function RunTimer({ elapsedMs, resumedAt }: { elapsedMs: number | null; resumedAt: number | null }): ReactElement {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => {
      setNow(Date.now());
    }, FIGHT_TIMER_TICK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, []);
  return (
    <span className="run-timer" data-testid={fightTestid.timer}>
      <span className="run-timer__label">{t("Run time")}</span>{" "}
      <span className="run-timer__value">{formatRunTime(elapsedMs === null ? 0 : playedMs(elapsedMs, resumedAt, now))}</span>
    </span>
  );
}
