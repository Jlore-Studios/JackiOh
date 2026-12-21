// A hand that springs (#3347): when a card leaves or arrives, the fan reflows and each card that moved
// slides from where it was to where it now sits, on board.css's `translate` transition (an overshoot at
// full card motion), instead of jumping. FLIP: read each slot's layout place after a render that changes the hand, set the
// slot back at its old place with no transition, force a layout, and let go. View state only (CLAUDE.md rule 7).
// #8546: a transition moves only on a frame the browser draws, so a timer ends each spring that is still in flight past its
// own end: with no frame drawn (CI's headless Chrome), a card stayed at its old place, past a phone's edge after a resize.

import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";

import { HAND_SPRING_GRACE_MS, HAND_SPRING_MIN_PX } from "./config.ts";

/**
 * `before − after` for each key in both maps whose move is at least `minPx` either way: how far back from
 * its new place a card has to start to look as if it never moved. A key that is new or gone has no
 * place to spring from, and a nudge under `minPx` is rounding, so neither is returned.
 */
export function flipDeltas(
  before: ReadonlyMap<string, number>,
  after: ReadonlyMap<string, number>,
  minPx: number,
): Map<string, number> {
  const deltas = new Map<string, number>();
  for (const [key, left] of after) {
    const was = before.get(key);
    if (was === undefined) continue;
    const delta = was - left;
    if (Math.abs(delta) >= minPx) deltas.set(key, delta);
  }
  return deltas;
}

/** #8397: joins `keys` into the one string the hook compares. */
const KEY_JOIN = "\u0000";

/**
 * Springs the `.hand-slot`s under `root` after each render whose `keys` differ from the last. `keys[i]` names slot i (a
 * card's instance id, or a back's index), so no attribute is added to the DOM. The place is `offsetLeft`, the layout's
 * own, which the slot's tilt, lift and spring leave alone, so a hover or a spring in flight is never mistaken for a move.
 * #8397: a read forces a layout, and both hands render on every commit, so equal keys (by value) read nothing.
 */
export function useHandSpring(root: RefObject<HTMLElement | null>, keys: readonly string[]): void {
  const places = useRef<Map<string, number>>(new Map());
  const placed = useRef<string | null>(null);
  // #8546: the timers that end the springs in flight. A change of the hand leaves them be, so a card still springing
  // when the next change comes is ended on time too; they go with the hand.
  const timers = useRef<Set<number>>(new Set());
  const joined = keys.join(KEY_JOIN);

  useLayoutEffect(() => {
    const element = root.current;
    if (element === null || joined === placed.current) return;
    placed.current = joined;
    const named = keysOf(joined);
    const slots = Array.from(element.querySelectorAll<HTMLElement>(".hand-slot"));
    const after = placesOf(slots, named);
    const moved = flipDeltas(places.current, after, HAND_SPRING_MIN_PX);
    places.current = after;
    if (moved.size === 0) return;
    const sprung: HTMLElement[] = [];
    named.forEach((key, i) => {
      const slot = slots[i];
      const delta = moved.get(key);
      if (slot === undefined || delta === undefined) return;
      slot.style.transition = "none";
      slot.style.translate = `${String(delta)}px 0`;
      sprung.push(slot);
    });
    // One layout for all of them, then let go: the CSS transition runs each from its old place.
    void element.offsetWidth;
    for (const slot of sprung) {
      slot.style.transition = "";
      slot.style.translate = "";
    }
    endOnTime(sprung, timers.current);
  }, [root, joined]);

  useEffect(() => {
    const pending = timers.current;
    return () => {
      for (const timer of pending) window.clearTimeout(timer);
      pending.clear();
    };
  }, []);

  // #8397: a resize moves the slots with no change of keys: forget the stale places, so the next change springs nothing.
  // (A ResizeObserver re-reading them forced a layout on every change of the hand's width.)
  useEffect(() => {
    const forget = (): void => {
      places.current = new Map();
    };
    window.addEventListener("resize", forget);
    return () => {
      window.removeEventListener("resize", forget);
    };
  }, []);
}

/**
 * #8546: ends each spring of `slots` (its `translate` transition) that is still in flight `HAND_SPRING_GRACE_MS` past the
 * latest one's end, on a timer, which runs whether or not the browser draws a frame. Listing a slot's animations brings
 * its style up to date, which starts the transition the let-go above set off; jsdom lists none, and a still motion
 * setting (`--anim-scale` 0) starts none, so neither sets a timer.
 */
function endOnTime(slots: readonly HTMLElement[], timers: Set<number>): void {
  const springs = slots.flatMap(springsOf);
  if (springs.length === 0) return;
  const lastEnd = Math.max(...springs.map((spring) => Number(spring.effect?.getComputedTiming().endTime ?? 0)));
  const timer = window.setTimeout(() => {
    timers.delete(timer);
    for (const spring of springs) {
      if (spring.playState === "running") spring.finish();
    }
  }, lastEnd + HAND_SPRING_GRACE_MS);
  timers.add(timer);
}

/** The `translate` transitions running on `slot`: its spring, or none where the browser cannot list animations (jsdom). */
function springsOf(slot: HTMLElement): Animation[] {
  if (typeof slot.getAnimations !== "function") return [];
  return slot
    .getAnimations()
    .filter((animation) => "transitionProperty" in animation && animation.transitionProperty === "translate");
}

/** The keys `joined` was joined from. */
function keysOf(joined: string): string[] {
  return joined === "" ? [] : joined.split(KEY_JOIN);
}

/** Each key's slot's `offsetLeft`: slot i is named by `keys[i]`. */
function placesOf(slots: readonly HTMLElement[], keys: readonly string[]): Map<string, number> {
  const after = new Map<string, number>();
  keys.forEach((key, i) => {
    const slot = slots[i];
    if (slot !== undefined) after.set(key, slot.offsetLeft);
  });
  return after;
}
