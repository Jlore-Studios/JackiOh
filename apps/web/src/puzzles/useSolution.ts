// The solution one puzzle was asked for, of either game (R8360003, R9974000): the request, then the line it answered.

import { useCallback, useState } from "react";

import { readFailureOf } from "../net/gate.ts";
import type { SolutionRequest } from "./PuzzleResult.tsx";

type Asked<M> = { puzzleId: string } & (Exclude<SolutionRequest, { kind: "idle" }> | { kind: "line"; line: M[] });

export type Solution<M> = {
  /** Null until it has come. */
  line: M[] | null;
  /** What the result says of the request. */
  request: SolutionRequest;
  ask: () => void;
  /** A new try drops the last failure, and leaves a request still out to answer. */
  onTry: () => void;
  putAway: () => void;
};

/** `read` asks the server for a puzzle's line. The same one for the screen's life. */
export function useSolution<M>(puzzleId: string, read: (puzzleId: string) => Promise<M[]>): Solution<M> {
  const [asked, setAsked] = useState<Asked<M> | null>(null);
  const ask = useCallback((): void => {
    setAsked({ puzzleId, kind: "loading" });
    // An answer is dropped once another puzzle's solution has been asked for.
    const settle = (next: Asked<M>): void => {
      setAsked((current) => (current?.puzzleId === puzzleId ? next : current));
    };
    read(puzzleId).then(
      (line) => {
        settle({ puzzleId, kind: "line", line });
      },
      (cause: unknown) => {
        settle({ puzzleId, kind: "failed", reason: readFailureOf(cause).message });
      },
    );
  }, [puzzleId, read]);
  const onTry = useCallback((): void => {
    setAsked((current) => (current?.kind === "failed" ? null : current));
  }, []);
  const putAway = useCallback((): void => {
    setAsked(null);
  }, []);
  const here = asked !== null && asked.puzzleId === puzzleId ? asked : null;
  return {
    line: here?.kind === "line" ? here.line : null,
    request: here === null || here.kind === "line" ? { kind: "idle" } : here,
    ask,
    onTry,
    putAway,
  };
}
