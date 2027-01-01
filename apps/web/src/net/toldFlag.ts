// A yes or no of the server's that several screens read and any answer may tell: null until one says
// (`battlegroundsOpen.ts`, `jlardsOpen.ts`, `guestPlay.ts`). It imports nothing of ours, since `gate.ts` writes to all three.

import { useSyncExternalStore } from "react";

export type ToldFlag = {
  now: () => boolean | null;
  note: (next: boolean | null) => void;
  /** A hook: what is known, drawn again when that changes. */
  useTold: () => boolean | null;
};

export function toldFlag(): ToldFlag {
  let told: boolean | null = null;
  const listeners = new Set<() => void>();
  const now = (): boolean | null => told;
  const subscribe = (listener: () => void): (() => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  return {
    now,
    note: (next) => {
      if (next === told) return;
      told = next;
      for (const listener of [...listeners]) listener();
    },
    useTold: () => useSyncExternalStore(subscribe, now, now),
  };
}
