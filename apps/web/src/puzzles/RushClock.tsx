// A Rush's time left (#8361): counted from the server's deadline on the server's clock, never from a local start.

import type { ReactElement } from "react";

import { DeadlineCountdown } from "../game/DeadlineCountdown.tsx";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";

export function RushClock({ deadline, skew }: { deadline: number; skew: number }): ReactElement {
  return (
    <DeadlineCountdown
      deadline={deadline - skew}
      tickMs={RUSH_TICK_MS}
      urgentMs={RUSH_URGENT_MS}
      className="puzzle-clock"
      testid={puzzlesTestid.rushClock}
      calm="false"
    />
  );
}
