// How many keyword marks a phone's badge stack has the room to name, the rest folding into its "+n": the duel's
// (`FieldBadges.tsx`) and a Battlegrounds portrait's (`battlegrounds/TableBadges.tsx`).

import { useLayoutEffect, useState, type RefObject } from "react";

const sizeOf = (box: Element): string => `${String(box.clientWidth)}x${String(box.clientHeight)}`;

/**
 * Counted down from `most`, the face's own cap, while `overflows` says the marks drawn run past their room, to 0, where
 * the "+n" alone stands for every mark. `boxOf` is the box whose size sets that room: it measures again when that box
 * changes size. A stack whose marks change starts over by its `key`. Both functions must be the same on every render.
 */
export function useMarkRoom(
  stackRef: RefObject<HTMLElement | null>,
  most: number,
  overflows: (stack: HTMLElement) => boolean,
  boxOf: (stack: HTMLElement) => Element | null,
): number {
  // A new object forces a measure.
  const [fit, setFit] = useState({ room: most });
  useLayoutEffect(() => {
    const element = stackRef.current;
    if (element !== null && fit.room > 0 && overflows(element)) setFit({ room: fit.room - 1 });
  }, [fit, stackRef, overflows]);
  useLayoutEffect(() => {
    const box = stackRef.current === null ? null : boxOf(stackRef.current);
    if (box === null || typeof ResizeObserver === "undefined") return undefined;
    let size = sizeOf(box);
    const observer = new ResizeObserver(() => {
      const now = sizeOf(box);
      if (now === size) return;
      size = now;
      setFit({ room: most });
    });
    observer.observe(box);
    return () => {
      observer.disconnect();
    };
  }, [most, stackRef, boxOf]);
  return fit.room;
}
