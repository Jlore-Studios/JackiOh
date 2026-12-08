// A media query the stylesheet also reads, followed live: one copy for every hook that follows one
// (`phoneBar.ts`, `useOsReducedMotion.ts`, the Patch notes legend, the shortcut hints). A host without
// `matchMedia` has no list and nothing to follow. One `MediaQueryList` is kept per query text, since
// `useSyncExternalStore` reads the snapshot on every render of every card (#6062); what was kept is
// dropped when `window.matchMedia` is a different function, which is what a test's swap does.

let keptFor: Window["matchMedia"] | null = null;
const kept = new Map<string, MediaQueryList>();

/** `text`'s `MediaQueryList`, or null where the host has no `matchMedia` or it throws. */
export function queryList(text: string): MediaQueryList | null {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return null;
  const matchMedia = window.matchMedia;
  if (keptFor !== matchMedia) {
    kept.clear();
    keptFor = matchMedia;
  }
  const known = kept.get(text);
  if (known !== undefined) return known;
  try {
    const query = window.matchMedia(text);
    kept.set(text, query);
    return query;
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
