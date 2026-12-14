// A media query the stylesheet also reads, followed live: one copy for every hook that follows one
// (`phoneBar.ts`, `useOsReducedMotion.ts`, the Patch notes legend, the shortcut hints, the hero tray's
// `heroLayout.ts`, the tutorial coach's dock). A host without
// `matchMedia` has no list and nothing to follow. #6062: each query text's list is asked for once and
// kept, since `useSyncExternalStore` reads it on every render of every card; everything kept is dropped
// when `window.matchMedia` is a different function from the one it came from, as a test's swap makes it.

const kept = new Map<string, MediaQueryList>();
let keptFrom: typeof window.matchMedia | null = null;

/** `text`'s `MediaQueryList`, or null where the host has no `matchMedia` or it throws. */
export function queryList(text: string): MediaQueryList | null {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return null;
  if (keptFrom !== window.matchMedia) {
    kept.clear();
    keptFrom = window.matchMedia;
  }
  const known = kept.get(text);
  if (known !== undefined) return known;
  try {
    const list = window.matchMedia(text);
    kept.set(text, list);
    return list;
  } catch {
    return null;
  }
}

/** Calls `onChange` whenever `text` flips; the unsubscribe `useSyncExternalStore` takes. */
export function subscribeTo(text: string, onChange: () => void): () => void {
  const query = queryList(text);
  if (query === null || typeof query.addEventListener !== "function") return () => undefined;
  query.addEventListener("change", onChange);
  return () => {
    query.removeEventListener("change", onChange);
  };
}
