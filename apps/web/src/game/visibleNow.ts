// R6516000: the one clock that only shows a time. A display-only redraw draws nothing while the tab is
// hidden and draws once when the tab shows (R3205000's rule for a local redraw: no read, no ticket, so
// nothing is lost by waiting). Every other repeating timer is a paced poll (`pollWhileVisible`) or says
// why it keeps running in `hidden-tab-ticks.test.ts`.

import { useEffect, useRef, useState } from "react";

/**
 * `Date.now()`, drawn again every `everyMs` while the tab is visible and `on`. A hidden tab's tick draws
 * nothing, and `visibilitychange` showing the tab draws the caught-up time at once. A bare
 * `visibilitychange` wake, not `pageWake`: an `online` wake would draw with nobody looking. While `on` is
 * false nothing runs, and turning it on again draws the time as of then.
 */
export function useVisibleNow(everyMs: number, on = true): number {
  // A fresh object each tick redraws even when `Date.now()` has not moved (WatchClock reads its own clock).
  const [drawn, setDrawn] = useState(() => ({ now: Date.now() }));
  const wasOff = useRef(!on);
  useEffect(() => {
    if (!on) {
      wasOff.current = true;
      return undefined;
    }
    if (wasOff.current) {
      wasOff.current = false;
      setDrawn({ now: Date.now() });
    }
    const timer = window.setInterval(() => {
      if (document.visibilityState === "hidden") return;
      setDrawn({ now: Date.now() });
    }, everyMs);
    const onShow = (): void => {
      if (document.visibilityState === "visible") setDrawn({ now: Date.now() });
    };
    document.addEventListener("visibilitychange", onShow);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onShow);
    };
  }, [everyMs, on]);
  return drawn.now;
}
