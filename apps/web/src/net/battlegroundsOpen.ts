// Whether the server has Battlegrounds open (R9249050), for all that shows the mode: its routes, their titles, the Play
// hub's card and the command menu. Null until an answer says; every account read does (`gate.ts`), and a
// Battlegrounds address asks for itself (R9262000).

import { useSyncExternalStore } from "react";

let open: boolean | null = null;
const listeners = new Set<() => void>();

export function battlegroundsOpenNow(): boolean | null {
  return open;
}

export function noteBattlegroundsOpen(next: boolean | null): void {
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

export function useBattlegroundsOpen(): boolean | null {
  return useSyncExternalStore(subscribe, battlegroundsOpenNow, battlegroundsOpenNow);
}
