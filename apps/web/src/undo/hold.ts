// R2119000: a deletion is undone, not asked. Deleting a deck or trio, or removing a friend, takes it off
// the screen at once and holds its request for `UNDO_WINDOW_MS` behind the toast, one at a time. A second
// within `UNDO_REPEAT_MS` is a double click and is refused (R3059000). The server decides every deletion (rule 7).

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

/** Undo is offered until the request goes. */
export const UNDO_WINDOW_MS = 8000;

/** A deletion this soon after the last one taken is a double click, and is refused (R3059000). */
export const UNDO_REPEAT_MS = 500;

/** A test hands a manual one (`game/deckbuilder/testkit.ts`). */
export type UndoTimer = {
  setTimeout(run: () => void, ms: number): unknown;
  clearTimeout(handle: unknown): void;
};

const BROWSER_TIMER: UndoTimer = {
  setTimeout: (run, ms) => globalThis.setTimeout(run, ms),
  clearTimeout: (handle) => {
    globalThis.clearTimeout(handle as ReturnType<typeof globalThis.setTimeout>);
  },
};

export type HeldDeletion = {
  /** Worded when drawn, so a language switch changes them. */
  words: () => string;
  /** `keepalive` when the page is going away. A failure is the screen's to show. */
  send: (keepalive: boolean) => void;
  /** The item comes back where it was, and nothing is sent. */
  restore: () => void;
};

export type UndoHold = {
  held: HeldDeletion | null;
  /**
   * Holds a deletion, sending any held before it at once, and returns `true`. Returns `false`, sending and
   * holding nothing, when it comes within `UNDO_REPEAT_MS` of the last one taken: the caller then leaves
   * its item where it is. The guard ends with the hold (R3059000), so a deletion right after Undo,
   * `sendNow`, the page hiding, the window's end or leaving the screen is taken.
   */
  hold: (deletion: HeldDeletion) => boolean;
  undo: () => void;
  /** Before something that needs it gone (a new deck at the cap). */
  sendNow: () => void;
};

export function useUndoHold(timer: UndoTimer = BROWSER_TIMER): UndoHold {
  const [held, setHeld] = useState<HeldDeletion | null>(null);
  const current = useRef<HeldDeletion | null>(null);
  const handle = useRef<unknown>(null);
  /** Non-null while a deletion was just taken. */
  const repeat = useRef<unknown>(null);
  const timerRef = useRef(timer);
  useLayoutEffect(() => {
    timerRef.current = timer;
  }, [timer]);

  const release = useCallback((): HeldDeletion | null => {
    const deletion = current.current;
    if (deletion === null) return null;
    if (handle.current !== null) {
      timerRef.current.clearTimeout(handle.current);
      handle.current = null;
    }
    if (repeat.current !== null) {
      timerRef.current.clearTimeout(repeat.current);
      repeat.current = null;
    }
    current.current = null;
    setHeld(null);
    return deletion;
  }, []);

  const send = useCallback(
    (keepalive: boolean): void => {
      release()?.send(keepalive);
    },
    [release],
  );

  const hold = useCallback(
    (deletion: HeldDeletion): boolean => {
      if (repeat.current !== null) return false;
      send(false);
      current.current = deletion;
      setHeld(deletion);
      handle.current = timerRef.current.setTimeout(() => {
        handle.current = null;
        send(false);
      }, UNDO_WINDOW_MS);
      // A refused call leaves this timer, so a third press after the guard ends is taken.
      repeat.current = timerRef.current.setTimeout(() => {
        repeat.current = null;
      }, UNDO_REPEAT_MS);
      return true;
    },
    [send],
  );

  const undo = useCallback((): void => {
    release()?.restore();
  }, [release]);

  const sendNow = useCallback((): void => {
    send(false);
  }, [send]);

  // Leaving the page sends at once, as a request that outlives it; leaving the screen sends too.
  useEffect(() => {
    const onPageHide = (): void => {
      send(true);
    };
    const onVisibility = (): void => {
      if (document.visibilityState === "hidden") send(true);
    };
    window.addEventListener("pagehide", onPageHide);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("pagehide", onPageHide);
      document.removeEventListener("visibilitychange", onVisibility);
      send(false);
    };
  }, [send]);

  return { held, hold, undo, sendNow };
}
