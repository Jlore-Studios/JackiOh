// R768000: a list a replay or a puzzle stands in for comes back where it was: its box's scroll, and the page's own in a
// short window, where the page scrolls instead (R1581000). Whichever does not scroll is 0.

import { useCallback, useLayoutEffect, useRef, type RefObject } from "react";

/** `open`: the replay or the puzzle is on screen. Put `box` on the scrolling box; call `remember` before opening. */
export function useKeptScroll(open: boolean): { box: RefObject<HTMLDivElement | null>; remember: () => void } {
  const box = useRef<HTMLDivElement | null>(null);
  const kept = useRef<{ box: number; page: number } | null>(null);
  const remember = useCallback((): void => {
    if (box.current !== null) kept.current = { box: box.current.scrollTop, page: window.scrollY };
  }, []);
  // Before the first paint, so the list is never seen at its top.
  useLayoutEffect(() => {
    if (open || kept.current === null || box.current === null) return;
    box.current.scrollTop = kept.current.box;
    window.scrollTo(0, kept.current.page);
    kept.current = null;
  }, [open]);
  return { box, remember };
}
