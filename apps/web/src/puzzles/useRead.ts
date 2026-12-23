// One read of a Puzzles screen: loading, what failed, or the answer; `retry` starts over and `again` keeps what is drawn.

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";

type Answered<T> = { kind: "ready"; value: T } | { kind: "failed"; failure: ReadFailure };
type Held<T> = { key: string; asked: number; answered: Answered<T> };

export type Read<T> = ({ kind: "loading" } | Answered<T>) & {
  /** The answer's own number, so the same answer read twice is told apart. */
  round: number;
  /** A read is out while an answer is drawn. */
  busy: boolean;
  retry: () => void;
  again: () => void;
};

/**
 * `key` names what is read: another key drops the last answer. Null reads nothing. `keep`: a failed re-read leaves the
 * answer already drawn, for a read no button waits on.
 */
export function useRead<T>(key: string | null, call: () => Promise<T>, keep = true): Read<T> {
  const [held, setHeld] = useState<Held<T> | null>(null);
  const [asked, setAsked] = useState(0);
  const latest = useRef({ call, keep });
  useLayoutEffect(() => {
    latest.current = { call, keep };
  });
  useEffect(() => {
    if (key === null) return undefined;
    let live = true;
    latest.current.call().then(
      (value) => {
        if (live) setHeld({ key, asked, answered: { kind: "ready", value } });
      },
      (cause: unknown) => {
        if (!live) return;
        const failure = readFailureOf(cause);
        setHeld((before) =>
          latest.current.keep && before?.key === key && before.answered.kind === "ready"
            ? { ...before, asked }
            : { key, asked, answered: { kind: "failed", failure } },
        );
      },
    );
    return () => {
      live = false;
    };
  }, [key, asked]);
  const again = useCallback((): void => {
    setAsked((count) => count + 1);
  }, []);
  const retry = useCallback((): void => {
    setHeld(null);
    setAsked((count) => count + 1);
  }, []);
  if (held === null || held.key !== key) return { kind: "loading", round: asked, busy: true, retry, again };
  return { ...held.answered, round: held.asked, busy: held.asked !== asked, retry, again };
}
