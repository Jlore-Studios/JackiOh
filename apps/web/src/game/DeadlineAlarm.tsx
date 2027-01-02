// #9823: the match clock's last seconds (R439's beats by R506, R6125000's one buzz) for a clock that is only a
// deadline: the Battlegrounds shop's and a Rush's. Rule 7: presentation only; whoever runs the clock ends it.

import { useEffect, useState, type ReactElement } from "react";

import { BoardScopeContext } from "../audio/boardScope.ts";
import { useAlarmScope } from "../audio/useAlarmScope.ts";
import { useTurnClockAlarm } from "../audio/useTurnClockAlarm.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";
import { CLOCK_SLOW_TICK_MS, DEADLINE_ALARM_TICK_MS, TURN_CLOCK_LEAD_MS } from "./clockConstants.ts";
import { defaultMonotonic } from "./net.ts";

function Beats({ left, from }: { left: number; from: number }): null {
  useTurnClockAlarm(left, true, document.visibilityState === "hidden", from);
  useRopeBuzz(left, true);
  return null;
}

/**
 * Draws nothing. Mount it once for the whole countdown, above whatever remounts inside it (R6224000): its memory is what
 * keeps a second from sounding twice and the phone from buzzing twice. `until` is on this tab's monotonic clock
 * (see `anchorDeadline`), never the wall clock. Its tick keeps running while the tab is hidden, since the alarm
 * plans ahead from each one (R506).
 *
 * `from`: the ms left at which its clock turns urgent, where the beats start. `restartMs`: a deadline told again more
 * than this much later is the clock started again, which warns afresh; without it the clock never starts again.
 */
export function DeadlineAlarm({
  until,
  from,
  restartMs = Infinity,
  monotonic = defaultMonotonic,
}: {
  until: number;
  from: number;
  restartMs?: number;
  /** Ticks from this source, so a wall-clock step moves no beat. */
  monotonic?: () => number;
}): ReactElement {
  const [now, setNow] = useState(() => monotonic());
  // Each answer tells the deadline again, later by however long it was on its way: the earliest is the nearest, and a
  // countdown that never goes back up arms nothing twice.
  const [earliest, setEarliest] = useState(until);
  if (until < earliest || until > earliest + restartMs) setEarliest(until);
  const left = Math.max(0, earliest - now);
  const done = left <= 0;
  // Slow outside the warning, fast inside it (R439, R506): no beat is scheduled out there, while a 1 s
  // cadence in here skips beats on an off-second deadline. The lead starts the fast pace before the
  // first beat, as the match clock's does.
  const everyMs = left <= from + TURN_CLOCK_LEAD_MS ? DEADLINE_ALARM_TICK_MS : CLOCK_SLOW_TICK_MS;
  useEffect(() => {
    if (done) return undefined;
    const timer = window.setInterval(() => {
      setNow(monotonic());
    }, everyMs);
    return () => {
      window.clearInterval(timer);
    };
  }, [done, everyMs, monotonic]);
  const scope = useAlarmScope();
  return (
    <BoardScopeContext.Provider value={scope}>
      <Beats left={Math.max(0, earliest - now)} from={from} />
    </BoardScopeContext.Provider>
  );
}
