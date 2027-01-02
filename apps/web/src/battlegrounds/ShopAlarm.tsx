// #9823: the phase's last seconds warn as the match clock's do (R439, R506, R6125000). Mounted beside `ShopClock`, not
// in it: the clock repaints once a second and the alarm reads its deadline faster.

import type { ReactElement } from "react";

import { MS_PER_SECOND } from "../game/clockConstants.ts";
import { DeadlineAlarm } from "../game/DeadlineAlarm.tsx";
import { CLOCK_RESTART_MS, CLOCK_URGENT_SECONDS } from "./config.ts";

/** Mount it only while the viewer still has something to lose when the time is up (R268), keyed by the phase. */
export function ShopAlarm({ deadline, monotonic }: { deadline: number | null; monotonic?: () => number }): ReactElement | null {
  if (deadline === null) return null;
  return <DeadlineAlarm until={deadline} from={CLOCK_URGENT_SECONDS * MS_PER_SECOND} restartMs={CLOCK_RESTART_MS} monotonic={monotonic} />;
}
