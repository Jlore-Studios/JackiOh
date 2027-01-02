// A guest's Puzzle Rush (R10637004, §17.11): the page keeps the run, by the numbers the server keeps an account's by, and
// the browser's judge says how each try went. The server deals the puzzles and is told nothing. A reload loses it.

import { useCallback, useEffect, useRef, useState } from "react";

import { RUSH_DURATION_MS, RUSH_GRACE_MS, RUSH_STRIKES } from "@jackioh/server-config";

import { getGuestRushPuzzle, type RushKind, type RushRun } from "../net/puzzles.ts";
import { defaultMonotonic } from "../game/net.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzlePlayed } from "./game.ts";
import { rushDeadlineMono, type RushPlay } from "./useRushRun.ts";

/** A run from now, with its first puzzle dealt. Times are on the monotonic clock. */
export function newGuestRun(rush: RushKind, puzzle: Puzzle, monotonic: () => number = defaultMonotonic): RushRun {
  const now = monotonic();
  return { id: "guest", rush, k: 0, score: 0, strikes: 0, now, startedAt: now, deadline: now + RUSH_DURATION_MS, finishedAt: null, puzzle };
}

/** `run` with its puzzle answered at `at`: over at the last strike, and past the deadline, when no more are dealt (R8358001). */
export function answeredAt(run: RushRun, solved: boolean, at: number): RushRun {
  if (run.finishedAt !== null) return run;
  if (at > run.deadline + RUSH_GRACE_MS) return { ...run, puzzle: null, finishedAt: at };
  const next = { ...run, k: run.k + 1, score: run.score + (solved ? 1 : 0), strikes: run.strikes + (solved ? 0 : 1) };
  return next.strikes >= RUSH_STRIKES || at > run.deadline ? { ...next, puzzle: null, finishedAt: at } : next;
}

export function useGuestRush(first: RushRun, options?: { monotonic?: () => number }): RushPlay {
  const monotonic = options?.monotonic ?? defaultMonotonic;
  const [run, setRun] = useState(first);
  // Anchored once when the run is first held, like an account run's `take`.
  const [receivedAt] = useState(() => monotonic());
  const [deal, setDeal] = useState(0);
  const [sending, setSending] = useState<RushPlay["sending"]>("no");
  const [last, setLast] = useState<RushPlay["last"]>(null);
  const dealt = useRef<string[]>(first.puzzle === null ? [] : [first.puzzle.id]);
  /** From an answer until the next puzzle is up, so one answer never counts twice. */
  const between = useRef(false);
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const { deadline, finishedAt, rush } = run;
  const deadlineMono = rushDeadlineMono(run, receivedAt);
  useEffect(() => {
    if (finishedAt !== null) return undefined;
    const timer = setTimeout(
      () => {
        setRun((held) => (held.finishedAt === null ? { ...held, puzzle: null, finishedAt: monotonic() } : held));
      },
      Math.max(0, deadlineMono + RUSH_GRACE_MS - monotonic()),
    );
    return () => {
      clearTimeout(timer);
    };
  }, [deadline, deadlineMono, finishedAt, monotonic]);

  const next = useCallback((): void => {
    setSending("sending");
    getGuestRushPuzzle(rush, dealt.current).then(
      (puzzle) => {
        if (!live.current) return;
        dealt.current = [...dealt.current, puzzle.id];
        between.current = false;
        setSending("no");
        setDeal((count) => count + 1);
        const at = monotonic();
        setRun((held) =>
          held.finishedAt !== null ? held : at > held.deadline ? { ...held, puzzle: null, finishedAt: at } : { ...held, puzzle },
        );
      },
      () => {
        if (live.current) setSending("undealt");
      },
    );
  }, [rush, monotonic]);

  const send = useCallback(
    (played: PuzzlePlayed): void => {
      if (between.current) return;
      between.current = true;
      const { solved } = played.verdict;
      const after = answeredAt(run, solved, monotonic());
      setRun(after);
      if (after.k !== run.k) setLast(solved ? "solved" : "strike");
      if (after.finishedAt === null) next();
    },
    [run, next, monotonic],
  );

  return { run, receivedAt, monotonic, deadlineMono, deal, failure: null, retry: next, sending, last, send, resend: next };
}
