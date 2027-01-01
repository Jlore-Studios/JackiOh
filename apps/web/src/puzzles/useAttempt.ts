// One try sent to the server (R8356001) and its answer, with a way to send it again. Presentation only (rule 7).
// R9529000: an account's try has one `Idempotency-Key`, so a try sent again answers as its first send did.

import { useCallback, useState } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import type { Puzzler } from "../net/puzzles.ts";

/** `P`: what was played, `A`: what the server answers it with. */
export type Tried<P, A> = {
  puzzleId: string;
  played: P;
  /** Null for a guest, whose try stores nothing. */
  key: string | null;
  sent: { kind: "sending" } | { kind: "answered"; answer: A } | { kind: "failed"; failure: ReadFailure };
};

export type Attempts<P, A> = { tried: Tried<P, A> | null; send: (puzzleId: string, played: P) => void; resend: () => void };

/** `ask` posts a try under its key. The same one for the screen's life. */
export function useAttempt<P, A>(
  who: Puzzler,
  ask: (puzzleId: string, played: P, key: string | null) => Promise<A>,
  onAnswered?: (answer: A) => void,
): Attempts<P, A> {
  const [tried, setTried] = useState<Tried<P, A> | null>(null);
  const post = useCallback(
    (puzzleId: string, played: P, key: string | null): void => {
      setTried({ puzzleId, played, key, sent: { kind: "sending" } });
      const settle = (sent: Tried<P, A>["sent"]): void => {
        setTried((current) => (current?.played === played ? { ...current, sent } : current));
      };
      ask(puzzleId, played, key).then(
        (answer) => {
          settle({ kind: "answered", answer });
          onAnswered?.(answer);
        },
        (cause: unknown) => {
          settle({ kind: "failed", failure: readFailureOf(cause) });
        },
      );
    },
    [ask, onAnswered],
  );
  const send = useCallback(
    (puzzleId: string, played: P): void => {
      post(puzzleId, played, who === "account" ? globalThis.crypto.randomUUID() : null);
    },
    [who, post],
  );
  const resend = useCallback((): void => {
    if (tried !== null) post(tried.puzzleId, tried.played, tried.key);
  }, [post, tried]);
  return { tried, send, resend };
}
