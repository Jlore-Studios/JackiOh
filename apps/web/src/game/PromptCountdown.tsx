// The time left to answer an open engine prompt, in its dialog: the scrim covers the control bar's clock.

import type { ReactElement } from "react";

import { defaultMonotonic } from "./Clock.tsx";
import { secondsLeft } from "./clockUrgency.ts";
import { TimeLeft } from "./TimeLeft.tsx";
import { useVisibleNow } from "./visibleNow.ts";

const TICK_MS = 1000;

/** `endsAt` is on this tab's monotonic clock, as the match clock is, never the wall clock; without one, nothing. */
export function PromptCountdown({ endsAt }: { endsAt: number | null | undefined }): ReactElement | null {
  const running = endsAt !== undefined && endsAt !== null;
  // For its repaint alone: the wall-clock time it returns is not the server's.
  useVisibleNow(TICK_MS, running);
  if (!running) return null;
  return <TimeLeft as="p" className="prompt-clock" testid="prompt-countdown" seconds={secondsLeft(endsAt - defaultMonotonic())} />;
}
