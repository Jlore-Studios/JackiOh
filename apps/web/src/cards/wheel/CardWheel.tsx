// A Marvel Snap-style card wheel (issue #124): the top card stands forward, the card under it peeks
// out right and the bottom card left; the viewer shuffles by buttons, scroll, tap, swipe or keyboard.
// Generic over what the cards are (anything with a face or a back), so other displays can reuse it:
// it enforces nothing and knows no rules, items in, an index out.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { CardBack } from "../CardBack.tsx";
import { CardFace } from "../CardFace.tsx";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { SHORTCUTS } from "../../shortcuts/shortcuts.ts";
import { isInspectKey } from "../inspect/keys.ts";
import { useInspectTrigger } from "../inspect/useInspectTrigger.tsx";
import type { FaceModel } from "../model.ts";

import "./wheel.css";

/** One card on the wheel: a face, or a back (`face: null`, whose name stays unknown). */
export type WheelItem = {
  /** Stable key for what it shows. */
  key: string;
  face: FaceModel | null;
  /** What a screen reader calls it ("Speciesist", "Unknown card"). */
  name: string;
  /** Where it sits, in words ("Top of pile", "Buried", "Bottom of pile"); shown under the primary. */
  note?: string;
  /**
   * R10178000: while it stands forward the card opens its inspect view, as a card on the board does (hover, a
   * touch hold, the inspect key), under this `key`, with `note` and `noteDetail` said above the face.
   */
  inspect?: { key: string; note?: string; noteDetail?: string };
};

export type CardWheelProps = {
  /** The cards in order, top (above) first. At least one. */
  items: readonly WheelItem[];
  /** The card standing forward at first. */
  defaultIndex?: number;
  /** Names the wheel for assistive tech: "Stack pile". */
  ariaLabel: string;
  /** Reports the primary card's index as the viewer shuffles. */
  onIndex?: (index: number) => void;
};

/** Test ids of the wheel. Every id starts with `wheel-`, never `card-` or `inspect-`. */
export const wheelTestid = {
  wheel: "wheel",
  card: "wheel-card",
  prev: "wheel-prev",
  next: "wheel-next",
  position: "wheel-position",
  note: "wheel-note",
} as const;

/** How far a swipe must travel to turn the wheel, in pixels. */
export const WHEEL_SWIPE_PX = 24;

function wrap(index: number, length: number): number {
  return ((index % length) + length) % length;
}

/**
 * Where an item stands beside the primary: 0 under it, -1 peeking left, +1 peeking right, anything
 * else off the wheel. Past the ends the wheel wraps.
 */
function displayOffset(at: number, index: number, length: number): number {
  const raw = at - index;
  // Two cards are just neighbours; three or more wrap around the ends.
  if (length > 2) {
    if (raw === length - 1) return -1;
    if (raw === 1 - length) return 1;
  }
  return raw;
}

export default function CardWheel({ items, defaultIndex = 0, ariaLabel, onIndex }: CardWheelProps): ReactElement {
  const [turned, setTurned] = useState(() => (items.length === 0 ? 0 : wrap(defaultIndex, items.length)));
  // A pile that shrinks while its wheel is open keeps a card forward: its new last one.
  const index = Math.max(0, Math.min(turned, items.length - 1));
  const touchX = useRef<number | null>(null);
  const single = items.length <= 1;

  const go = useCallback(
    (next: number) => {
      if (items.length === 0) return;
      const wrapped = wrap(next, items.length);
      if (wrapped !== index) {
        setTurned(wrapped);
        onIndex?.(wrapped);
      }
    },
    [index, items.length, onIndex],
  );

  const current = items[index];
  const forward = useRef<HTMLDivElement>(null);
  const inspect = useInspectTrigger(
    current === undefined || current.face === null || current.inspect === undefined ? null : { ...current.inspect, face: current.face },
    // Lines of code is a hidden stat in matches.
    { showLoc: false, keyHint: SHORTCUTS.inspect },
  );
  // A touch that became a look at the card is no swipe, however far the finger drifts before it lifts.
  useEffect(() => {
    if (inspect.open !== null) touchX.current = null;
  }, [inspect.open]);

  const wheel = (
    <div
      className="card-wheel"
      data-testid={wheelTestid.wheel}
      role="group"
      aria-roledescription="carousel"
      aria-label={ariaLabel}
      tabIndex={0}
      onKeyDown={(event) => {
        if (event.key === "ArrowLeft") go(index - 1);
        else if (event.key === "ArrowRight") go(index + 1);
        else if (event.key === "Home") go(0);
        else if (event.key === "End") go(items.length - 1);
        else if (isInspectKey(event) && forward.current !== null) inspect.openSheet(forward.current);
        else return;
        event.preventDefault();
      }}
      onWheel={(event) => {
        // A scroll turns the wheel the way a page would go: down for deeper.
        if (event.deltaY === 0 && event.deltaX === 0) return;
        go(index + (event.deltaY + event.deltaX > 0 ? 1 : -1));
      }}
      onTouchStart={(event) => {
        touchX.current = event.touches[0]?.clientX ?? null;
      }}
      onTouchEnd={(event) => {
        const from = touchX.current;
        touchX.current = null;
        if (from === null) return;
        const dx = (event.changedTouches[0]?.clientX ?? from) - from;
        if (Math.abs(dx) >= WHEEL_SWIPE_PX) go(index + (dx < 0 ? 1 : -1));
      }}
    >
      <button type="button" className="card-wheel-turn" data-testid={wheelTestid.prev} aria-label={t("Previous card")} onClick={() => go(index - 1)} disabled={single}>
        ‹
      </button>
      <div className="card-wheel-stage" aria-live="polite">
        {items.map((item, at) => {
          const offset = displayOffset(at, index, items.length);
          if (offset !== 0) {
            const near = Math.abs(offset) === 1;
            return (
              <button
                key={item.key}
                type="button"
                className="card-wheel-card card-wheel-card--peek"
                data-testid={wheelTestid.card}
                data-offset={offset}
                data-face={item.face === null ? "back" : "face"}
                aria-label={t("Show {name}", { name: item.name })}
                aria-hidden={near ? undefined : true}
                tabIndex={near ? 0 : -1}
                onClick={() => go(at)}
              >
                {item.face === null ? <CardBack /> : <CardFace face={item.face} layout="full" />}
              </button>
            );
          }
          return (
            <div
              key={item.key}
              ref={forward}
              className="card-wheel-card card-wheel-card--primary"
              // A back draws nothing to read, so its name is the whole of it; a face keeps its own words.
              role={item.face === null ? "img" : "group"}
              aria-label={item.name}
              {...inspect.handlers}
              data-testid={wheelTestid.card}
              data-offset={offset}
              data-face={item.face === null ? "back" : "face"}
            >
              {item.face === null ? <CardBack /> : <CardFace face={item.face} layout="full" />}
            </div>
          );
        })}
      </div>
      <button type="button" className="card-wheel-turn" data-testid={wheelTestid.next} aria-label={t("Next card")} onClick={() => go(index + 1)} disabled={single}>
        ›
      </button>
      <div className="card-wheel-meta">
        <span className="card-wheel-position" data-testid={wheelTestid.position} data-index={index} data-count={items.length}>
          {`${formatNumber(index + 1)}${t(" of ")}${formatNumber(items.length)}`}
        </span>
        {current?.note === undefined ? null : (
          <span className="card-wheel-note" data-testid={wheelTestid.note}>
            {current.note}
          </span>
        )}
      </div>
    </div>
  );
  // Beside the wheel, never inside it: a scroll or a swipe in the open sheet would turn the wheel under it.
  return (
    <>
      {wheel}
      {inspect.overlay}
    </>
  );
}
