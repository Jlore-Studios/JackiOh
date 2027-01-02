// One Puzzle Rush run as the server holds it (#8361, §17.11): read, answered puzzle by puzzle, and read again when its
// clock says something changed. Every time is the server's (R8361000); nothing here decides a rule (rule 7).

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { RUSH_GRACE_MS } from "@jackioh/server-config";

import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { answerRush, getRush, type RushAnswer, type RushRun } from "../net/puzzles.ts";
import { defaultMonotonic } from "../game/net.ts";
import { RUSH_REREAD_MS, RUSH_SETTLE_MARGIN_MS } from "./config.ts";
import type { PuzzlePlayed } from "./game.ts";

const CONFLICT = 409;

export type RushPlay = {
  run: RushRun | null;
  /** Monotonic ms when the held run was taken, to anchor its deadline. */
  receivedAt: number;
  /** The monotonic source the anchor ticks from. */
  monotonic: () => number;
  /** The held run's deadline on the monotonic clock, or null with no run held. */
  deadlineMono: number | null;
  /** Counts the puzzles put on the board, so one dealt again starts over. */
  deal: number;
  /** The run would not read, with none held. */
  failure: ReadFailure | null;
  retry: () => void;
  /** `undealt`: a guest's answer counted, and the next puzzle did not come (R10637004). */
  sending: "no" | "sending" | "failed" | "undealt";
  /** How the last answer went. */
  last: "solved" | "strike" | null;
  send: (played: PuzzlePlayed) => void;
  resend: () => void;
};

type Held = { run: RushRun; receivedAt: number; deal: number; at: number };

/** The held run's deadline anchored to the monotonic clock at `take`. */
export function rushDeadlineMono(run: RushRun, receivedAt: number): number {
  return receivedAt + (run.deadline - run.now);
}

/** The server's clock now, derived from the monotonic anchor instead of the wall clock. */
export function rushServerNow(run: RushRun, receivedAt: number, monotonic: () => number = defaultMonotonic): number {
  return run.now + (monotonic() - receivedAt);
}

/** When a run is worth reading again, in ms from now; null once it is over. */
export function nextReadIn(run: RushRun, serverNow: number): number | null {
  if (run.finishedAt !== null) return null;
  if (serverNow < run.startedAt) return run.startedAt - serverNow;
  const settled = run.deadline + RUSH_GRACE_MS + RUSH_SETTLE_MARGIN_MS - serverNow;
  if (settled <= 0) return RUSH_REREAD_MS;
  return run.puzzle === null && serverNow < run.deadline ? Math.min(RUSH_REREAD_MS, settled) : settled;
}

export function useRushRun(id: string, first: RushRun | null, onAnswered?: () => void, options?: { monotonic?: () => number }): RushPlay {
  const monotonic = options?.monotonic ?? defaultMonotonic;
  const [held, setHeld] = useState<Held | null>(() => (first === null || first.id !== id ? null : { run: first, receivedAt: monotonic(), deal: 0, at: 0 }));
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const [asked, setAsked] = useState(held === null ? 1 : 0);
  const [sending, setSending] = useState<RushPlay["sending"]>("no");
  const [last, setLast] = useState<RushPlay["last"]>(null);
  const pending = useRef<{ k: number; played: PuzzlePlayed } | null>(null);
  const answered = useRef(onAnswered);
  useLayoutEffect(() => {
    answered.current = onAnswered;
  });

  /** `fresh`: the board's puzzle was answered, so whatever is dealt starts over. */
  const take = useCallback(
    (run: RushRun, fresh: boolean): void => {
      const receivedAt = monotonic();
      setFailure(null);
      setHeld((before) => {
        // A timed read already out may land after an answer that moved the run on: the answered puzzle stays gone.
        if (before !== null && run.k < before.run.k) return { ...before, at: before.at + 1 };
        return {
          run,
          receivedAt,
          deal: (before?.deal ?? 0) + (fresh ? 1 : 0),
          at: (before?.at ?? 0) + 1,
        };
      });
    },
    [monotonic],
  );

  useEffect(() => {
    if (asked === 0) return undefined;
    let live = true;
    getRush(id).then(
      (run) => {
        if (live) take(run, false);
      },
      (cause: unknown) => {
        if (!live) return;
        setFailure(readFailureOf(cause));
        // Counted as an answer, so the run already held is asked for again in its turn.
        setHeld((before) => (before === null ? null : { ...before, at: before.at + 1 }));
      },
    );
    return () => {
      live = false;
    };
  }, [asked, id, take]);

  useEffect(() => {
    if (held === null || sending === "sending") return undefined;
    const wait = nextReadIn(held.run, rushServerNow(held.run, held.receivedAt, monotonic));
    if (wait === null) return undefined;
    const timer = setTimeout(() => setAsked((count) => count + 1), wait);
    return () => {
      clearTimeout(timer);
    };
  }, [held, sending, monotonic]);

  const post = useCallback(
    (k: number, played: PuzzlePlayed): void => {
      pending.current = { k, played };
      setSending("sending");
      answerRush(id, k, played.log).then(
        (answer: RushAnswer) => {
          pending.current = null;
          setSending("no");
          setLast(answer.verdict.solved && !answer.tooFast ? "solved" : "strike");
          take(answer, true);
          answered.current?.();
        },
        (cause: unknown) => {
          if (readFailureOf(cause).status !== CONFLICT) {
            setSending("failed");
            return;
          }
          // The run moved on, ended or lost that puzzle: what it holds now is what is played.
          pending.current = null;
          getRush(id).then(
            (run) => {
              setSending("no");
              take(run, true);
              answered.current?.();
            },
            () => {
              setSending("failed");
            },
          );
        },
      );
    },
    [id, take],
  );
  const k = held?.run.k ?? 0;
  const send = useCallback((played: PuzzlePlayed): void => post(k, played), [post, k]);
  const resend = useCallback((): void => {
    if (pending.current !== null) {
      post(pending.current.k, pending.current.played);
      return;
    }
    setSending("sending");
    getRush(id).then(
      (run) => {
        setSending("no");
        take(run, true);
      },
      () => {
        setSending("failed");
      },
    );
  }, [post, id, take]);
  const retry = useCallback((): void => {
    setFailure(null);
    setAsked((count) => count + 1);
  }, []);
  return {
    run: held?.run ?? null,
    receivedAt: held?.receivedAt ?? monotonic(),
    monotonic,
    deadlineMono: held === null ? null : rushDeadlineMono(held.run, held.receivedAt),
    deal: held?.deal ?? 0,
    failure: held === null ? failure : null,
    retry,
    sending,
    last,
    send,
    resend,
  };
}
