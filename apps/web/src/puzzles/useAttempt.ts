// One try sent to the server (R8356001) and its answer, with a way to send it again. Presentation only (rule 7).

import { useCallback, useState } from "react";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { sendAttempt, type AttemptAnswer, type AttemptMode, type Puzzler } from "../net/puzzles.ts";
import type { PuzzlePlayed } from "./game.ts";

export type Tried = {
  puzzleId: string;
  played: PuzzlePlayed;
  sent: { kind: "sending" } | { kind: "answered"; answer: AttemptAnswer } | { kind: "failed"; failure: ReadFailure };
};

export type Attempts = { tried: Tried | null; send: (puzzleId: string, played: PuzzlePlayed) => void; resend: () => void; clear: () => void };

export function useAttempt(who: Puzzler, mode: AttemptMode, onAnswered?: (answer: AttemptAnswer) => void): Attempts {
  const [tried, setTried] = useState<Tried | null>(null);
  const send = useCallback(
    (puzzleId: string, played: PuzzlePlayed): void => {
      setTried({ puzzleId, played, sent: { kind: "sending" } });
      const settle = (sent: Tried["sent"]): void => {
        setTried((current) => (current?.played === played ? { ...current, sent } : current));
      };
      sendAttempt(who, { puzzleId, mode, log: played.log, clientMs: played.clientMs }).then(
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
  const resend = useCallback((): void => {
    if (tried !== null) send(tried.puzzleId, tried.played);
  }, [send, tried]);
  const clear = useCallback((): void => {
    setTried(null);
  }, []);
  return { tried, send, resend, clear };
}
