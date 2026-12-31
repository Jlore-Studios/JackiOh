// How many of a card's named keyword marks its corner stack draws before the "+n" (`FieldBadges.tsx` in the
// duel, `battlegrounds/TableBadges.tsx` on the table): from the face's own cap down to what the room holds.

import { useLayoutEffect, useRef, useState, type RefObject } from "react";

/** Half a pixel of rounding in the layout does not count as running out. */
export const SLACK_PX = 0.5;

/**
 * The ref the stack takes, and how many marks it draws: from `drawn` (the face's own cap) down to 0, where the "+n"
 * alone stands for every mark. The "+n" is never dropped while there is a mark to draw, so the measure stops at 0 even
 * if the stack still `overflows`. The third is the measure these marks were drawn for, a new object for each.
 */
export function useMarkRoom(drawn: number, overflows: (stack: HTMLElement) => boolean): [RefObject<HTMLSpanElement | null>, number, object] {
  const stack = useRef<HTMLSpanElement>(null);
  // A new object forces a measure.
  const [fit, setFit] = useState({ room: drawn });
  useLayoutEffect(() => {
    const element = stack.current;
    if (element !== null && fit.room > 0 && overflows(element)) setFit({ room: fit.room - 1 });
  }, [fit, overflows]);
  // A box that changes size measures again, from the face's cap.
  useLayoutEffect(() => {
    const box = stack.current?.parentElement;
    if (box == null || typeof ResizeObserver === "undefined") return undefined;
    let size = `${box.clientWidth}x${box.clientHeight}`;
    const observer = new ResizeObserver(() => {
      const now = `${box.clientWidth}x${box.clientHeight}`;
      if (now === size) return;
      size = now;
      setFit({ room: drawn });
    });
    observer.observe(box);
    return () => observer.disconnect();
  }, [drawn]);
  return [stack, fit.room, fit];
}
