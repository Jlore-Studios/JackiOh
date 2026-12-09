// #6128: the elements under a pointer event, hit-tested once per event. The drag layer and the aim hover both
// read every `pointermove`, and a release reads twice; a new event hit-tests again, so each reads its own point.

const stacks = new WeakMap<Event, readonly Element[]>();

/** What is under `event`'s point, topmost first; empty in jsdom, which has no `elementsFromPoint`. */
export function stackUnder(event: MouseEvent): readonly Element[] {
  const kept = stacks.get(event);
  if (kept !== undefined) return kept;
  let stack: readonly Element[];
  try {
    stack = document.elementsFromPoint(event.clientX, event.clientY);
  } catch {
    stack = [];
  }
  stacks.set(event, stack);
  return stack;
}
