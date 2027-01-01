// Whether the server lets a visitor with no account play online (`GUEST_PLAY`, R10420004), as `battlegroundsOpen.ts` is
// for Battlegrounds: null until an answer says. Every account read does (`gate.ts`), and a signed-out screen asks.

import { useEffect, useSyncExternalStore } from "react";

import { ApiRequestError, getDeviceAccounts } from "./api.ts";

const NOT_FOUND = 404;

let on: boolean | null = null;
const listeners = new Set<() => void>();

function guestPlayNow(): boolean | null {
  return on;
}

export function noteGuestPlay(next: boolean | null): void {
  if (next === on) return;
  on = next;
  for (const listener of [...listeners]) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** `ask`: a signed-out screen, which no account read answers. A read that fails says nothing, so the screen stays as it is. */
export function useGuestPlay(ask: boolean): boolean {
  const known = useSyncExternalStore(subscribe, guestPlayNow, guestPlayNow);
  const asking = ask && known === null;
  useEffect(() => {
    if (!asking) return;
    getDeviceAccounts().then(
      () => {
        noteGuestPlay(true);
      },
      (cause: unknown) => {
        if (cause instanceof ApiRequestError && cause.status === NOT_FOUND) noteGuestPlay(false);
      },
    );
  }, [asking]);
  return known === true;
}
