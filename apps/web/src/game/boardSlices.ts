// #8852: which part of the board a queue step or a highlight changed. `Board` draws again on every step of the animation
// queue, and nearly every step names one or two elements, so each region under it (a zone, a seat, a hand) is memoized on
// its own slice of the two wide props: the runner's `animating` map and the `highlight`. A region drawn again for another
// region's change was most of a move's renders. Every other prop counts by identity, so a prop added later is never missed.

import { sameHighlightAt } from "./cardHighlight.ts";
import { testid, type AnimatingMap, type Highlight } from "./contract.ts";

/** Whether `prev` and `next` hold the same members. */
export function sameMembers(prev: ReadonlySet<string>, next: ReadonlySet<string>): boolean {
  return prev === next || (prev.size === next.size && [...prev].every((id) => next.has(id)));
}

/** Whether every prop but `sliced` is the same object. */
export function sameButFor<P extends object>(prev: P, next: P, sliced: ReadonlySet<string>): boolean {
  const keys = new Set([...Object.keys(prev), ...Object.keys(next)]);
  for (const key of keys) {
    if (sliced.has(key)) continue;
    if (!Object.is((prev as Record<string, unknown>)[key], (next as Record<string, unknown>)[key])) return false;
  }
  return true;
}

/** Whether the runner plays the same on every element of `ids`. */
export function sameAnimatingAt(prev: AnimatingMap | undefined, next: AnimatingMap | undefined, ids: readonly string[]): boolean {
  return prev === next || ids.every((id) => prev?.get(id) === next?.get(id));
}

/** Every element the runner plays something else on now, or stopped playing. */
export function changedAnimating(prev: AnimatingMap | undefined, next: AnimatingMap | undefined): string[] {
  if (prev === next) return [];
  const changed: string[] = [];
  for (const [id, type] of prev ?? []) if (next?.get(id) !== type) changed.push(id);
  for (const id of next?.keys() ?? []) if (prev?.has(id) !== true) changed.push(id);
  return changed;
}

/** The testids whose word in a highlight's sets differs, or null when the change is one no set's testid carries. */
export function changedHighlight(prev: Highlight | undefined, next: Highlight | undefined): string[] | null {
  if (prev === next) return [];
  const changed: string[] = [];
  for (const key of new Set([...Object.keys(prev ?? {}), ...Object.keys(next ?? {})]) as Set<keyof Highlight>) {
    const a = prev?.[key];
    const b = next?.[key];
    if (a === b) continue;
    if ((a !== undefined && !(a instanceof Set)) || (b !== undefined && !(b instanceof Set))) return null;
    for (const id of a ?? []) if (b?.has(id) !== true) changed.push(id);
    for (const id of b ?? []) if (a?.has(id) !== true) changed.push(id);
  }
  return changed;
}

/** Whether the cards `instanceIds` name, each drawn under `testIdOf` it, are played on and lit as they were. */
export function sameCardsAt(
  prev: { animating?: AnimatingMap | undefined; highlight?: Highlight | undefined },
  next: { animating?: AnimatingMap | undefined; highlight?: Highlight | undefined },
  instanceIds: readonly string[],
  testIdOf: (instanceId: string) => string,
): boolean {
  if (prev.animating === next.animating && prev.highlight === next.highlight) return true;
  return instanceIds.every((instanceId) => {
    const testId = testIdOf(instanceId);
    return (
      sameAnimatingAt(prev.animating, next.animating, [testId, testid.card(instanceId), testid.switchPosition(instanceId)]) &&
      sameHighlightAt(prev.highlight, next.highlight, { testId, instanceId })
    );
  });
}
