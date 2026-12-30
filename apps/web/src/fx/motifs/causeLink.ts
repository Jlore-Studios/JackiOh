// R8519001: the one language of cause and effect: a straight line from the card that did something to each
// thing it reached, drawn over the entry it plays in. The entry already names its cause and its links from
// the redacted view alone (game/causes.ts), so nothing here reads an event.

import type { AnimationEntry } from "../../game/animations.ts";
import { FX_LINK_AIM_Y, FX_LINK_CAST_DELAY_MS, FX_LINK_MIN_PX, FX_LINK_TAIL_MS } from "../constants.ts";
import type { FxBox, FxLinkCue } from "../types.ts";

/** The links of `entry`: none with effects Off (`intensity` 0), nor where nothing animates (an entry of no length). */
export function planCauseLinks(entry: AnimationEntry, intensity: number): FxLinkCue[] {
  if (!(intensity > 0) || entry.durationMs === 0 || entry.cause === undefined) return [];
  const delayMs = entry.cast === undefined ? 0 : FX_LINK_CAST_DELAY_MS;
  return entry.cause.links.map((link) => ({
    kind: "link",
    link,
    from: { kind: "testid", testid: link.from },
    to: { kind: "testid", testid: link.to },
    delayMs,
    durationMs: Math.max(0, entry.durationMs - delayMs) + FX_LINK_TAIL_MS,
  }));
}

/** Where a line starts, how long it is and how far it turns from pointing right. */
export type LinkSpan = { x: number; y: number; length: number; turnDeg: number };

/** The share of the way from (`x`, `y`) along (`dx`, `dy`) spent inside `box`, as [enters, leaves], 0 to 1. */
function through(box: FxBox, x: number, y: number, dx: number, dy: number): [number, number] {
  let enters = 0;
  let leaves = 1;
  for (const [at, by, low, high] of [[x, dx, box.x, box.x + box.width], [y, dy, box.y, box.y + box.height]] as const) {
    if (by === 0) continue;
    const [near, far] = [(low - at) / by, (high - at) / by];
    enters = Math.max(enters, Math.min(near, far));
    leaves = Math.min(leaves, Math.max(near, far));
  }
  return [enters, leaves];
}

/**
 * The line between two boxes, from edge to edge, so it covers neither; never shorter than `FX_LINK_MIN_PX`. It
 * leaves the first's center for a point above the second's: the lines to a row of cards then fan out, each
 * apart from the next and off the center of the cards it passes.
 */
export function linkSpan(from: FxBox, to: FxBox): LinkSpan {
  const ax = from.x + from.width / 2;
  const ay = from.y + from.height / 2;
  const dx = to.x + to.width / 2 - ax;
  const dy = to.y + to.height * FX_LINK_AIM_Y - ay;
  const whole = Math.hypot(dx, dy);
  if (whole === 0) return { x: ax - FX_LINK_MIN_PX / 2, y: ay, length: FX_LINK_MIN_PX, turnDeg: 0 };
  const start = through(from, ax, ay, dx, dy)[1];
  const end = through(to, ax, ay, dx, dy)[0];
  const length = Math.max(FX_LINK_MIN_PX, (end - start) * whole);
  // Boxes that touch or overlap leave no gap: the shortest line then stands centered where they meet.
  const at = (start + end) / 2 - length / whole / 2;
  return { x: ax + dx * at, y: ay + dy * at, length, turnDeg: (Math.atan2(dy, dx) * 180) / Math.PI };
}
