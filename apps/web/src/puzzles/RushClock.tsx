// A Rush's time left (#8361): the anchored deadline on the monotonic clock, never a local start.

import type { ReactElement } from "react";

import { DeadlineCountdown } from "../game/DeadlineCountdown.tsx";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";

export function RushClock({ deadline, monotonic }: { deadline: number; monotonic?: () => number }): ReactElement {
  return (
    <DeadlineCountdown
      deadline={deadline}
      monotonic={monotonic}
      tickMs={RUSH_TICK_MS}
      urgentMs={RUSH_URGENT_MS}
      className="puzzle-clock"
      testid={puzzlesTestid.rushClock}
      calm="false"
    />
  );
}
