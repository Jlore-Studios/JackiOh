// Where the parts of the board stand on the screen, for what is drawn over it (#9952).

import { useLayoutEffect, useState } from "react";

export type Spot = { x: number; y: number; width: number; height: number };

/** The middle of each of `wanted`'s elements within `over`, measured as it is drawn and again when its size changes. */
export function useSpots(over: HTMLElement | null, wanted: Readonly<Record<string, string>>): ReadonlyMap<string, Spot> {
  const [spots, setSpots] = useState<ReadonlyMap<string, Spot>>(new Map());
  const key = JSON.stringify(wanted);
  useLayoutEffect(() => {
    if (over === null) return undefined;
    const board = over.parentElement;
    const measure = (): void => {
      const from = over.getBoundingClientRect();
      const found = Object.entries(JSON.parse(key) as Record<string, string>).flatMap(([name, selector]): [string, Spot][] => {
        const box = board?.querySelector(selector)?.getBoundingClientRect();
        if (box === undefined) return [];
        return [[name, { x: box.left + box.width / 2 - from.left, y: box.top + box.height / 2 - from.top, width: box.width, height: box.height }]];
      });
      setSpots(new Map(found));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    observer.observe(over);
    return () => {
      observer.disconnect();
    };
  }, [over, key]);
  return spots;
}
