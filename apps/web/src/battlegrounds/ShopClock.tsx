// The phase's clock. The host ends the phase; this only shows how long is left, and warns in the last seconds as the
// match clock does (R439, R506, R6125000).

import type { ReactElement } from "react";

import { formatClock } from "../game/Clock.tsx";
import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { DeadlineAlarm } from "../game/DeadlineAlarm.tsx";
import { useVisibleNow } from "../game/visibleNow.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { CLOCK_RESTART_MS, CLOCK_TICK_MS, CLOCK_URGENT_SECONDS } from "./config.ts";
import { bgTestid } from "./testids.ts";

const URGENT_MS = CLOCK_URGENT_SECONDS * MS_PER_SECOND;

/** `owed`: the viewer still has something to lose when the time is up; without it the clock stays silent (R268). */
export function ShopClock({ deadline, owed = true }: { deadline: number | null; owed?: boolean }): ReactElement | null {
  useLocale();
  const now = useVisibleNow(CLOCK_TICK_MS, deadline !== null);
  if (deadline === null) return null;
  const left = Math.max(0, deadline - now);
  return (
    <>
      <span
        className="bg-clock"
        role="timer"
        aria-label={t("Time left")}
        data-testid={bgTestid.clock}
        data-urgent={left <= URGENT_MS ? "true" : undefined}
      >
        {formatClock(left)}
      </span>
      {owed ? <DeadlineAlarm until={deadline} from={URGENT_MS} restartMs={CLOCK_RESTART_MS} /> : null}
    </>
  );
}
