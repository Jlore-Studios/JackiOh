// The Collection's reads: a panel starts on what the last visit kept (R2125000), and a failed one offers Try again (#1691).

import { useEffect, useState } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { cachedRead, subscribeKept } from "../net/readCache.ts";

export type Read<T> =
  | { kind: "loading" }
  | { kind: "ready"; value: T }
  | ({ kind: "error"; retry: () => void } & ReadFailure);

function startOf<T>(kept: (token: string) => T | undefined, token: string): Read<T> {
  const value = kept(token);
  return value === undefined ? { kind: "loading" } : { kind: "ready", value };
}

/**
 * One panel's read, when it mounts and each time Try again asks for it again. R2125000: a panel with
 * a kept answer starts on it, and a read that fails behind an answer keeps it and says nothing.
 */
export function useRead<T>(
  token: string,
  load: (token: string) => Promise<T>,
  kept: (token: string) => T | undefined,
  followedPath?: string,
): Read<T> {
  // The read is held with the token it belongs to: after an account switch the other account's
  // answer is never drawn, and a failed read keeps only what this account's own cache holds.
  const [held, setHeld] = useState<{ token: string; read: Read<T> }>(() => ({ token, read: startOf(kept, token) }));
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let canceled = false;
    load(token)
      .then((value) => {
        if (!canceled) setHeld({ token, read: { kind: "ready", value } });
      })
      .catch((cause: unknown) => {
        if (canceled) return;
        setHeld((previous) => {
          const current = previous.token === token ? previous.read : startOf(kept, token);
          if (current.kind === "ready") return { token, read: current };
          return {
            token,
            read: {
              kind: "error",
              ...readFailureOf(cause),
              retry: () => {
                setHeld({ token, read: { kind: "loading" } });
                setAttempt((before) => before + 1);
              },
            },
          };
        });
      });
    return () => {
      canceled = true;
    };
  }, [token, load, kept, attempt]);

  // R4568000: while mounted, a read with a path to follow redraws from the kept answer as soon as this
  // device's own write folds into it. A forgotten answer (undefined) leaves what is drawn alone, and an
  // identical value (another account's write) redraws nothing.
  useEffect(() => {
    if (followedPath === undefined) return undefined;
    return subscribeKept(followedPath, () => {
      const next = cachedRead<T>(token, followedPath);
      if (next === undefined) return;
      setHeld((previous) => {
        if (previous.token !== token) return previous;
        if (previous.read.kind === "ready" && Object.is(previous.read.value, next)) return previous;
        return { token, read: { kind: "ready", value: next } };
      });
    });
  }, [followedPath, token, kept]);

  return held.token === token ? held.read : startOf(kept, token);
}
