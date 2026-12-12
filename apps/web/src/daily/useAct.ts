// One request at a time from a daily screen's controls; its failure is the screen's one error.

import { useState } from "react";

import { attempt, messageOf } from "../net/errors.ts";

/** Runs `work` unless one is running, replacing the last error; `onSettled` runs once it settles. */
export function useAct(onSettled?: () => void): { busy: boolean; error: string | null; act: (work: () => Promise<void>) => void } {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const act = (work: () => Promise<void>): void => {
    if (busy) return;
    setBusy(true);
    setError(null);
    attempt(work)
      .then(
        () => undefined,
        (cause: unknown) => {
          setError(messageOf(cause));
        },
      )
      .finally(() => {
        setBusy(false);
        onSettled?.();
      });
  };
  return { busy, error, act };
}
