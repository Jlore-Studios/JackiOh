// R9562000: a phone's screen stays on while something runs that the player can lose (a live match, a queue
// wait, a Rush), with the browser's Screen Wake Lock. Presentation only (CLAUDE.md rule 7): a browser
// without it, or one that refuses (battery saver), changes nothing and says nothing.
//
// The browser drops a lock when the page hides, so the page turning visible asks again. A bare
// `visibilitychange` wake, not `pageWake`: an `online` wake is no sign that anybody is looking.

import { useEffect } from "react";

/** A release that fails leaves nothing to do. */
function release(lock: WakeLockSentinel): void {
  lock.release().catch(() => undefined);
}

/** R9562000: holds one screen wake lock of its own while `on` and the page is visible. */
export function useScreenAwake(on: boolean): void {
  useEffect(() => {
    if (!on) return undefined;
    // Typed as always there, and absent from older browsers and pages that are not secure.
    const wakeLock = (navigator as { wakeLock?: WakeLock }).wakeLock;
    if (wakeLock === undefined) return undefined;
    let over = false;
    let held: WakeLockSentinel | null = null;
    // The newest ask. A hide ends it: the browser may still refuse or grant it after the page shows again,
    // and that answer must neither stop the new ask nor leave a second lock.
    let asked = 0;
    let waiting = false;
    const ask = async (): Promise<void> => {
      if (document.visibilityState !== "visible" || waiting || (held !== null && !held.released)) return;
      waiting = true;
      asked += 1;
      const mine = asked;
      try {
        const lock = await wakeLock.request("screen");
        if (over || mine !== asked) release(lock);
        else held = lock;
      } catch {
        // Refused: nothing changes, and the next ask is the next time the page shows.
      } finally {
        if (mine === asked) waiting = false;
      }
    };
    const onVisibility = (): void => {
      if (document.visibilityState === "visible") {
        void ask();
        return;
      }
      asked += 1;
      waiting = false;
    };
    document.addEventListener("visibilitychange", onVisibility);
    void ask();
    return () => {
      over = true;
      document.removeEventListener("visibilitychange", onVisibility);
      if (held !== null) release(held);
    };
  }, [on]);
}
