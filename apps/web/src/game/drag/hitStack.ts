// #6128: the elements under a pointer event, hit-tested once per event however many listeners read it.
//
// The drag layer (`DragLayer.tsx`) and the aim hover (`aim/useHoveredAimTarget.ts`) both listen to every
// `pointermove` on `window`, and while an attacker is dragged both read what is under the pointer: two
// `elementsFromPoint` calls on one event, at one point, over one DOM (neither changes the DOM between them:
// their state updates render later). The stack is kept for the event that asked, so the second reader, and a
// release's second read (its drop and its refused zone), reuse the first's. A new event hit-tests again, so the
// last move and the release always read their own point.

const stacks = new WeakMap<Event, readonly Element[]>();

/** What is under `event`'s point, topmost first; empty where the document cannot say (jsdom). */
export function stackUnder(event: MouseEvent): readonly Element[] {
  const kept = stacks.get(event);
  if (kept !== undefined) return kept;
  let stack: readonly Element[];
  try {
    stack = document.elementsFromPoint(event.clientX, event.clientY);
  } catch {
    // jsdom has no elementsFromPoint: nothing is under the pointer.
    stack = [];
  }
  stacks.set(event, stack);
  return stack;
}
