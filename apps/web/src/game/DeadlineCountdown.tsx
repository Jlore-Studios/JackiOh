// The time left until a deadline, as the shop and a Rush show it (#10613). It only shows: whoever
// owns the deadline ends the phase, and the alarms are their own.

import type { ReactElement } from "react";

import { secondsLeft } from "./clockUrgency.ts";
import { TimeLeft } from "./TimeLeft.tsx";
import { useVisibleNow } from "./visibleNow.ts";

export function DeadlineCountdown({
  deadline,
  tickMs,
  urgentMs,
  className,
  testid,
  calm,
}: {
  /** On the device's clock: a caller on the server's takes its skew off. Null draws nothing and runs no tick. */
  deadline: number | null;
  tickMs: number;
  urgentMs: number;
  className: string;
  testid: string;
  /** `data-urgent` while not urgent; left out, the attribute is absent. */
  calm?: "false";
}): ReactElement | null {
  const now = useVisibleNow(tickMs, deadline !== null);
  if (deadline === null) return null;
  const left = deadline - now;
  return <TimeLeft as="span" className={className} testid={testid} seconds={secondsLeft(left)} urgent={left <= urgentMs ? "true" : calm} />;
}
