// Whether the server has Jlore Jlards open (#10375), for all that shows the mode, as `battlegroundsOpen.ts` is for
// Battlegrounds: null until an answer says. Every account read does (`gate.ts`), and a Jlards address asks for itself.

import { useSyncExternalStore } from "react";

let open: boolean | null = null;
const listeners = new Set<() => void>();

export function jlardsOpenNow(): boolean | null {
  return open;
}

export function noteJlardsOpen(next: boolean | null): void {
  if (next === open) return;
  open = next;
  for (const listener of [...listeners]) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useJlardsOpen(): boolean | null {
  return useSyncExternalStore(subscribe, jlardsOpenNow, jlardsOpenNow);
}
