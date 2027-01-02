// Whether the server lets a visitor with no account play online (`GUEST_PLAY`, R10420004), as `battlegroundsOpen.ts` is
// for Battlegrounds: null until an answer says. Every account read does (`gate.ts`), and a signed-out screen asks.

import { useEffect, useState } from "react";

import { ApiRequestError, getDeviceAccounts } from "./api.ts";
import { toldFlag } from "./toldFlag.ts";

const NOT_FOUND = 404;

const guestPlay = toldFlag();

export const noteGuestPlay = guestPlay.note;

/** `ask`: a signed-out screen, which no account read answers. A read that fails says nothing, so the screen stays as it is. */
export function useGuestPlay(ask: boolean): boolean {
  return useGuestPlayAnswer(ask) === true;
}

/** As `useGuestPlay`, and null while the answer is still out. A read that failed is a no here, and told to nobody else. */
export function useGuestPlayAnswer(ask: boolean): boolean | null {
  const known = guestPlay.useTold();
  const [failed, setFailed] = useState(false);
  const asking = ask && known === null;
  useEffect(() => {
    if (!asking) return;
    getDeviceAccounts().then(
      () => {
        noteGuestPlay(true);
      },
      (cause: unknown) => {
        if (cause instanceof ApiRequestError && cause.status === NOT_FOUND) noteGuestPlay(false);
        else setFailed(true);
      },
    );
  }, [asking]);
  return known ?? (failed ? false : null);
}
