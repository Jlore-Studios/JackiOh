// A small bar of controls over the board spot the pointer or the focus is on (#936 B62, R1838000):
// what the Duos card bar (duos/CardActions.tsx) and the Trade control (game/TradeControl.tsx) share.
// Nothing here is a rule: it says which spot is pointed at and where its element sits, and the caller
// decides what the bar offers from the view and `legal`.
//
// THE FOCUS. Pointing at a hero, a zone or a hand card (a mouse over it, a tap on it, the keyboard's
// focus on it) puts the bar on it. It stays `graceMs` after the pointer leaves its card, so the
// pointer can reach it, and goes on Escape and on a press elsewhere; `close` takes it off after a pick.
//
// THE BOXES. The bar and anything else laid over the board sits at the box of the element the board
// draws for a spot (`duos/spots.ts`), re-measured when something can have moved it (a commit, a resize, a scroll, an animation or the shake of the board), not every frame.
//
// THE EDGES. A bar is centered on its card (`translate(-50%, ...)` in its sheet), so on a card at the
// end of a row it would hang off the screen; `useBarCenter` moves only the center it returns (its caller
// writes it to `translate`, never `left`/`top`, #7659), as far as it takes to keep the bar inside the
// range it is given, and not at all while the bar has no measured width.

import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { BOARD_MOVED_EVENT } from "../fx/anchors.ts";
import { sameSpot, spotOfElement, type BoardSpot } from "../duos/spots.ts";
import { testidSelector } from "./contract.ts";

export type Box = { left: number; top: number; width: number; height: number };

const NO_BOXES: ReadonlyMap<string, Box> = new Map();

function onBar(target: EventTarget | null, barClass: string): boolean {
  return target instanceof Element && target.closest(`.${barClass}`) !== null;
}

function elementOf(target: EventTarget | null): Element | null {
  return target instanceof Element ? target : null;
}

function sameBoxes(a: ReadonlyMap<string, Box>, b: ReadonlyMap<string, Box>): boolean {
  if (a.size !== b.size) return false;
  for (const [id, box] of a) {
    const other = b.get(id);
    if (other === undefined) return false;
    if (other.left !== box.left || other.top !== box.top || other.width !== box.width || other.height !== box.height) {
      return false;
    }
  }
  return true;
}

/**
 * Whether a CSS animation or transition that ends is running under `host`: what can move a box
 * without a resize, a scroll or a commit (a card lifting under the pointer, a unit's attack). One
 * that never ends (a breath, a glow) is no reason to follow, so a prompt on an idle board costs no
 * frames. False where the browser cannot list animations (jsdom).
 */
function boxesMoving(host: HTMLElement): boolean {
  if (typeof document.getAnimations !== "function") return false;
  return document.getAnimations().some((animation) => {
    if (animation.playState !== "running") return false;
    const target = (animation.effect as { target?: Element | null } | null)?.target;
    if (target === undefined || target === null || !host.contains(target)) return false;
    return Number.isFinite(animation.effect?.getComputedTiming().endTime ?? Infinity);
  });
}

/** What starts, ends or cancels a CSS animation or transition: the events that can move a box. */
const MOTION_STARTS = ["transitionrun", "animationstart"] as const;
const MOTION_ENDS = ["transitionend", "transitioncancel", "animationend", "animationcancel"] as const;

/**
 * The boxes of the elements `idsKey` names ("|"-joined testids) inside `host`: relative to `host`
 * (`origin: "host"`, for a bar positioned inside it), or to the viewport (`"viewport"`, for a fixed
 * one). They are measured when something can have moved them, as `GigaPlacement.tsx` does: after
 * every commit, on a window `resize` or `orientationchange`, when the fx layer's board shake moves the board (`BOARD_MOVED_EVENT`), on a `scroll` of any ancestor (capture
 * phase), when `host` is resized, and when a CSS animation or transition starts or ends. Only while
 * such an animation runs does a frame follow it, and the frames stop with it: an idle board
 * schedules none. State changes only when a box really moved.
 */
export function useBoxes(
  host: HTMLElement | null,
  idsKey: string,
  origin: "host" | "viewport" = "host",
): ReadonlyMap<string, Box> {
  const [boxes, setBoxes] = useState<ReadonlyMap<string, Box>>(NO_BOXES);
  const remeasure = useRef<(() => void) | null>(null);
  useLayoutEffect(() => {
    if (idsKey === "") return undefined;
    const ids = idsKey.split("|");
    let live = true;
    let frame: number | null = null;
    const measure = (): void => {
      if (!live || host === null) return;
      const from = origin === "host" ? host.getBoundingClientRect() : { left: 0, top: 0 };
      const next = new Map<string, Box>();
      for (const id of ids) {
        const element = host.querySelector(testidSelector(id));
        if (element === null) continue;
        const rect = element.getBoundingClientRect();
        next.set(id, { left: rect.left - from.left, top: rect.top - from.top, width: rect.width, height: rect.height });
      }
      setBoxes((previous) => (sameBoxes(previous, next) ? previous : next));
    };
    // While a finite animation runs under the host the boxes may move every frame: follow it, and stop with it.
    const follow = (): void => {
      frame = null;
      measure();
      if (live && host !== null && boxesMoving(host) && typeof requestAnimationFrame === "function") {
        frame = requestAnimationFrame(follow);
      }
    };
    const onMotionStart = (): void => {
      if (frame === null && host !== null && typeof requestAnimationFrame === "function") {
        frame = requestAnimationFrame(follow);
      }
    };
    measure();
    // An animation already running when the boxes are first measured ends with an event, but started before this listened.
    if (host !== null && boxesMoving(host)) onMotionStart();
    remeasure.current = measure;
    window.addEventListener(BOARD_MOVED_EVENT, measure);
    window.addEventListener("resize", measure);
    window.addEventListener("orientationchange", measure);
    window.addEventListener("scroll", measure, true);
    for (const type of MOTION_STARTS) document.addEventListener(type, onMotionStart, true);
    for (const type of MOTION_ENDS) document.addEventListener(type, measure, true);
    const observer = host !== null && typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    if (host !== null) observer?.observe(host);
    return () => {
      live = false;
      remeasure.current = null;
      if (frame !== null && typeof cancelAnimationFrame === "function") cancelAnimationFrame(frame);
      window.removeEventListener(BOARD_MOVED_EVENT, measure);
      window.removeEventListener("resize", measure);
      window.removeEventListener("orientationchange", measure);
      window.removeEventListener("scroll", measure, true);
      for (const type of MOTION_STARTS) document.removeEventListener(type, onMotionStart, true);
      for (const type of MOTION_ENDS) document.removeEventListener(type, measure, true);
      observer?.disconnect();
    };
  }, [host, idsKey, origin]);
  // Every commit can move a zone (a row that grew, a card that landed): measure after it.
  useLayoutEffect(() => {
    remeasure.current?.();
  });
  // No ids, no boxes, whatever an earlier set of ids left.
  return idsKey === "" ? NO_BOXES : boxes;
}

/**
 * The center a bar of `barWidth` takes so that it lies inside `[min, max]`: `center` itself when it
 * fits there, else the nearest one that does, and the middle of the range when the bar is wider.
 */
export function clampBarCenter(center: number, barWidth: number, min: number, max: number): number {
  const half = barWidth / 2;
  if (max - min <= barWidth) return (min + max) / 2;
  return Math.min(Math.max(center, min + half), max - half);
}

/**
 * Where to center a bar over a card whose center is `center`, kept inside `within` (the viewport, or
 * the element a bar is positioned in; `center` is in the same space). Returns the callback ref for the
 * bar's element and the center to use. Until the bar and the range have a size (the first frame,
 * jsdom), the center is returned as it is. The bar's width and the range are measured as they change
 * (a locale's text, a window resize), not every frame.
 */
export function useBarCenter(
  center: number,
  within: "viewport" | HTMLElement | null,
): [(element: HTMLElement | null) => void, number] {
  const [bar, setBar] = useState<HTMLElement | null>(null);
  const [measure, setMeasure] = useState({ width: 0, min: 0, max: 0 });
  useLayoutEffect(() => {
    if (bar === null) return undefined;
    const update = (): void => {
      const max = within === "viewport" ? document.documentElement.clientWidth
        : within === null ? 0 : within.getBoundingClientRect().width;
      const width = bar.getBoundingClientRect().width;
      setMeasure((previous) => (previous.width === width && previous.max === max ? previous : { width, min: 0, max }));
    };
    update();
    window.addEventListener("resize", update);
    const observer = typeof ResizeObserver === "function" ? new ResizeObserver(update) : null;
    observer?.observe(bar);
    if (within !== "viewport" && within !== null) observer?.observe(within);
    return () => {
      window.removeEventListener("resize", update);
      observer?.disconnect();
    };
  }, [bar, within]);
  const fits = measure.width > 0 && measure.max > measure.min;
  return [setBar, fits ? clampBarCenter(center, measure.width, measure.min, measure.max) : center];
}

/** How long a card bar stays once the pointer has left its card, so the pointer can reach it. */
export const CARD_BAR_HOVER_GRACE_MS = 350;

/** The spot a bar of class `barClass` sits on inside `container`, and the way to take it off. */
export function useCardBarFocus(
  container: HTMLElement | null,
  barClass: string,
  graceMs: number,
): { focus: BoardSpot | null; close: () => void } {
  const [focus, setFocus] = useState<BoardSpot | null>(null);
  const clearTimer = useRef<number | null>(null);

  useEffect(() => {
    const host = container;
    if (host === null) return undefined;
    const cancelClear = (): void => {
      if (clearTimer.current === null) return;
      window.clearTimeout(clearTimer.current);
      clearTimer.current = null;
    };
    const clearSoon = (): void => {
      if (clearTimer.current !== null) return;
      clearTimer.current = window.setTimeout(() => {
        clearTimer.current = null;
        setFocus(null);
      }, graceMs);
    };
    const point = (spot: BoardSpot): void => {
      cancelClear();
      setFocus((current) => (sameSpot(current, spot) ? current : spot));
    };
    // Whether the last pointer was a finger. Nothing hovers on a phone, so a tap's bar stays until
    // the next press: the leave that ends every touch, and the mouse events a browser fires after a
    // tap (which carry no pointer type), close nothing.
    let touch = false;
    const noteKind = (event: Event): void => {
      const kind = (event as { pointerType?: unknown }).pointerType;
      if (typeof kind === "string" && kind !== "") touch = kind === "touch";
    };
    // A pointer or the focus arriving: the bar follows it onto a spot, and waits while it is on the bar.
    const over = (event: Event): void => {
      noteKind(event);
      if (onBar(event.target, barClass)) {
        cancelClear();
        return;
      }
      const spot = spotOfElement(elementOf(event.target));
      if (spot !== null) point(spot);
      else if (!touch) clearSoon();
    };
    // A press (a tap on a phone, where nothing hovers) moves the bar to its spot, or closes it.
    const down = (event: Event): void => {
      noteKind(event);
      if (onBar(event.target, barClass)) return;
      const spot = spotOfElement(elementOf(event.target));
      if (spot !== null) {
        point(spot);
        return;
      }
      cancelClear();
      setFocus(null);
    };
    const leave = (event: Event): void => {
      noteKind(event);
      if (!touch) clearSoon();
    };
    const key = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      cancelClear();
      setFocus(null);
    };
    host.addEventListener("pointerover", over);
    host.addEventListener("mouseover", over);
    host.addEventListener("focusin", over);
    host.addEventListener("pointerdown", down);
    host.addEventListener("pointerleave", leave);
    host.addEventListener("mouseleave", leave);
    window.addEventListener("keydown", key);
    return () => {
      host.removeEventListener("pointerover", over);
      host.removeEventListener("mouseover", over);
      host.removeEventListener("focusin", over);
      host.removeEventListener("pointerdown", down);
      host.removeEventListener("pointerleave", leave);
      host.removeEventListener("mouseleave", leave);
      window.removeEventListener("keydown", key);
      cancelClear();
    };
  }, [container, barClass, graceMs]);

  const close = (): void => {
    if (clearTimer.current !== null) {
      window.clearTimeout(clearTimer.current);
      clearTimer.current = null;
    }
    setFocus(null);
  };

  return { focus, close };
}
