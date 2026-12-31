// Whether a mode the server can close is open, asked where nothing has said yet (R9262000, R10378000): the mode's own
// screens, and the pages with a part for each mode (R10561000, R10561001).

import { useEffect, useState } from "react";

import { readFailureOf, type ReadFailure } from "./gate.ts";

export type ModeOpen = { open: boolean | null; failure: ReadFailure | null; retry: () => void };

/** `said` is what is known so far, `ask` a module's own function, and `wanted` false holds the question back. */
export function useModeOpen(said: boolean | null, ask: (signal: AbortSignal) => Promise<void>, wanted = true): ModeOpen {
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const [retry] = useState(() => (): void => {
    setFailure(null);
  });
  const asking = wanted && said === null && failure === null;
  useEffect(() => {
    if (!asking) return undefined;
    const request = new AbortController();
    ask(request.signal).catch((cause: unknown) => {
      if (!request.signal.aborted) setFailure(readFailureOf(cause));
    });
    return () => {
      request.abort();
    };
  }, [asking, ask]);
  return { open: said, failure, retry };
}
