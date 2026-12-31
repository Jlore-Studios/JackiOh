// What the mode's motions share: whether anything moves at all, their curves, and where a box lies over another.

import { reportClientError } from "../net/clientErrors.ts";
import { reducedMotionNow } from "../settings/motion.ts";

export const EASE = { out: "cubic-bezier(0.2, 0.7, 0.3, 1)", in: "cubic-bezier(0.5, 0, 0.9, 0.5)", over: "cubic-bezier(0.3, 1.5, 0.5, 1)" };

/** Nothing does under Reduce Motion, nor on a page nobody sees. */
export function canMove(): boolean {
  return typeof Element.prototype.animate === "function" && !document.hidden && !reducedMotionNow();
}

/**
 * R10353000: every motion of the mode starts here. It is drawn over what the screen says already, so one the browser refuses
 * is reported and left out; thrown while React commits, it would take the whole screen away.
 */
export function animate(what: Element, frames: Keyframe[], timing: KeyframeAnimationOptions): Animation | null {
  try {
    return what.animate(frames, timing);
  } catch (error) {
    reportClientError("error", error);
    return null;
  }
}

/** The same for a copy that goes once its motion is over, or at once if it has none. */
export function afterwards(gone: () => void, motion: Animation | null): void {
  if (motion === null) gone();
  else motion.finished.then(gone, gone);
}

export const middle = (rect: DOMRect): { x: number; y: number } => ({ x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });

/** What a box at `to` is moved and scaled by to lie over `from`. */
export function onto(from: DOMRect, to: DOMRect): string {
  const [a, b] = [middle(from), middle(to)];
  return `translate(${String(a.x - b.x)}px, ${String(a.y - b.y)}px) scale(${String(from.width / Math.max(to.width, 1))})`;
}
