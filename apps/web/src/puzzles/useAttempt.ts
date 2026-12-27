// One try sent to the server (R8356001) and its answer, with a way to send it again. Presentation only (rule 7).
// R9529000: an account's try has one `Idempotency-Key`, so a try sent again answers as its first send did.

import { useCallback, useState } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { sendAttempt, type AttemptAnswer, type AttemptMode, type Puzzler } from "../net/puzzles.ts";
import type { PuzzlePlayed } from "./game.ts";

export type Tried = {
  puzzleId: string;
  played: PuzzlePlayed;
  /** Null for a guest, whose try stores nothing. */
  key: string | null;
  sent: { kind: "sending" } | { kind: "answered"; answer: AttemptAnswer } | { kind: "failed"; failure: ReadFailure };
};

export type Attempts = { tried: Tried | null; send: (puzzleId: string, played: PuzzlePlayed) => void; resend: () => void };

export function useAttempt(who: Puzzler, mode: AttemptMode, onAnswered?: (answer: AttemptAnswer) => void): Attempts {
  const [tried, setTried] = useState<Tried | null>(null);
  const post = useCallback(
    (puzzleId: string, played: PuzzlePlayed, key: string | null): void => {
      setTried({ puzzleId, played, key, sent: { kind: "sending" } });
      const settle = (sent: Tried["sent"]): void => {
        setTried((current) => (current?.played === played ? { ...current, sent } : current));
      };
      sendAttempt(who, { puzzleId, mode, log: played.log, clientMs: played.clientMs }, key).then(
        (answer) => {
          settle({ kind: "answered", answer });
          onAnswered?.(answer);
        },
        (cause: unknown) => {
          settle({ kind: "failed", failure: readFailureOf(cause) });
        },
      );
    },
    [who, mode, onAnswered],
  );
  const send = useCallback(
    (puzzleId: string, played: PuzzlePlayed): void => {
      post(puzzleId, played, who === "account" ? globalThis.crypto.randomUUID() : null);
    },
    [who, post],
  );
  const resend = useCallback((): void => {
    if (tried !== null) post(tried.puzzleId, tried.played, tried.key);
  }, [post, tried]);
  return { tried, send, resend };
}
