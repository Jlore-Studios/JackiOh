// Whether the wait a mode's own screen saw has run out (`battlegrounds/Door.tsx`, `jlards/Door.tsx`). One left or answered
// by a game is the shell's to say.

import { useEffect, useRef, useState } from "react";

import { queueEnded, useWaiting } from "../net/liveGame.ts";

type Waiting = ReturnType<typeof useWaiting>;

/** What this tab waits in, whether `mode`'s wait ended by running out, and the way to put that line down. */
export function useWaitExpired(mode: NonNullable<Waiting>): { waiting: Waiting; expired: boolean; clear: () => void } {
  const waiting = useWaiting();
  const [expired, setExpired] = useState(false);
  const saw = useRef(waiting);
  useEffect(() => {
    if (saw.current === mode && waiting === null) setExpired(queueEnded());
    saw.current = waiting;
  }, [mode, waiting]);
  return {
    waiting,
    expired,
    clear: () => {
      setExpired(false);
    },
  };
}
