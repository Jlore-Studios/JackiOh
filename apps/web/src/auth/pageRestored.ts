// Back from another site's page can bring this one out of the browser's memory exactly as it was left, with
// no new load: a button turned off for the departure would stay off. `pageshow` with `persisted` says so.

import { useEffect, useEffectEvent } from "react";

/** Calls `onRestored` each time the browser brings this page back from memory. */
export function usePageRestored(onRestored: () => void): void {
  const restored = useEffectEvent(onRestored);
  useEffect(() => {
    const onPageShow = (event: PageTransitionEvent): void => {
      if (event.persisted) restored();
    };
    window.addEventListener("pageshow", onPageShow);
    return () => {
      window.removeEventListener("pageshow", onPageShow);
    };
  }, []);
}
