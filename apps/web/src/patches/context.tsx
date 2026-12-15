// The real source is the default, so screens need no provider; only a test's `PatchSourceProvider` brings another.

import { createContext, useContext, useEffect, useEffectEvent, useState, type ReactElement, type ReactNode } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { realPatchSource, type PatchSource } from "./source.ts";

const PatchSourceContext = createContext<PatchSource>(realPatchSource);

export function PatchSourceProvider({ source, children }: { source: PatchSource; children: ReactNode }): ReactElement {
  return <PatchSourceContext.Provider value={source}>{children}</PatchSourceContext.Provider>;
}

export function usePatchSource(): PatchSource {
  return useContext(PatchSourceContext);
}

export type Loaded<T> =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly value: T }
  | { readonly status: "error"; readonly retry: () => void; readonly failure: ReadFailure };

type Settled<T> = { key: string; attempt: number } & ({ ok: true; value: T } | { ok: false; failure: ReadFailure });

/** A read that settles after its key has moved on is dropped, never shown. */
export function useLoaded<T>(key: string, load: () => Promise<T>): Loaded<T> {
  const [attempt, setAttempt] = useState(0);
  const [settled, setSettled] = useState<Settled<T> | null>(null);
  // `load` closes over the same `key`; a new closure alone is not a new question.
  const read = useEffectEvent(load);

  useEffect(() => {
    let live = true;
    read().then(
      (value) => {
        if (live) setSettled({ key, attempt, ok: true, value });
      },
      (error: unknown) => {
        // Kept for whoever opens the console; the screen says it didn't load and offers a retry.
        console.error("The patch history did not load", error);
        if (live) setSettled({ key, attempt, ok: false, failure: readFailureOf(error) });
      },
    );
    return () => {
      live = false;
    };
  }, [key, attempt]);

  if (settled === null || settled.key !== key || settled.attempt !== attempt) return { status: "loading" };
  if (settled.ok) return { status: "ready", value: settled.value };
  return {
    status: "error",
    failure: settled.failure,
    retry: () => {
      setAttempt((count) => count + 1);
    },
  };
}
