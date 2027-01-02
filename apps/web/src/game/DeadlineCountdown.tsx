// The time left until a deadline, as the shop and a Rush show it (#10613). It only shows: whoever
// owns the deadline ends the phase, and the alarms are their own.

import type { ReactElement } from "react";

import { secondsLeft } from "./clockUrgency.ts";
import { TimeLeft } from "./TimeLeft.tsx";
import { defaultMonotonic } from "./net.ts";
import { useVisibleNow } from "./visibleNow.ts";

export function DeadlineCountdown({
  deadline,
  tickMs,
  urgentMs,
  className,
  testid,
  calm,
  monotonic = defaultMonotonic,
}: {
  /** On this tab's monotonic clock (see `anchorDeadline`), never the wall clock. Null draws nothing and runs no tick. */
  deadline: number | null;
  tickMs: number;
  urgentMs: number;
  className: string;
  testid: string;
  /** `data-urgent` while not urgent; left out, the attribute is absent. */
  calm?: "false";
  /** Ticks from this source, so a wall-clock step moves no readout; `useVisibleNow` is only the repaint. */
  monotonic?: () => number;
}): ReactElement | null {
  // For its repaint alone: the wall-clock time it returns is not the deadline's.
  useVisibleNow(tickMs, deadline !== null);
  if (deadline === null) return null;
  const left = deadline - monotonic();
  return <TimeLeft as="span" className={className} testid={testid} seconds={secondsLeft(left)} urgent={left <= urgentMs ? "true" : calm} />;
}
