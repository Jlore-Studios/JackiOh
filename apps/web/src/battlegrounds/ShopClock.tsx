// The phase's clock. The host ends the phase; this only shows how long is left.

import type { ReactElement } from "react";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { DeadlineCountdown } from "../game/DeadlineCountdown.tsx";
import { CLOCK_TICK_MS, CLOCK_URGENT_SECONDS } from "./config.ts";
import { bgTestid } from "./testids.ts";

export function ShopClock({ deadline, monotonic }: { deadline: number | null; monotonic?: () => number }): ReactElement {
  return (
    <DeadlineCountdown
      deadline={deadline}
      monotonic={monotonic}
      tickMs={CLOCK_TICK_MS}
      urgentMs={CLOCK_URGENT_SECONDS * MS_PER_SECOND}
      className="bg-clock"
      testid={bgTestid.clock}
    />
  );
}
