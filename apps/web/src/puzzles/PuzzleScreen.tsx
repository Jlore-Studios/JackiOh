// One puzzle played for Infinite, the Daily or the Hall of Fame (#8360, #8366): the board, the try sent to the server, its result, and the
// solution once a try was answered (R8356001: asking for it ends what that puzzle can count for).

import { useCallback, useState, type ReactElement } from "react";

import type { Action } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { readFailureOf } from "../net/gate.ts";
import { getSolution, type AttemptAnswer, type AttemptMode, type Puzzler } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzlePlayed } from "./game.ts";
import { LazyPuzzleBoard } from "./LazyPuzzleBoard.tsx";
import { PuzzleResult, type PuzzleResultProps, type SolutionRequest } from "./PuzzleResult.tsx";
import { useAttempt } from "./useAttempt.ts";
import { tierName } from "./words.ts";

export type PuzzleScreenProps = {
  puzzle: Puzzle;
  round?: number;
  who: Puzzler;
  mode: AttemptMode;
  ratedMode: boolean;
  heading: string;
  /** Shown beside the puzzle's, for an account. */
  ownRating: number | null;
  next: PuzzleResultProps["next"];
  onLeave: () => void;
  onAnswered?: (answer: AttemptAnswer) => void;
  /** R8366002: a Hall of Fame puzzle solved before, whose solution is shown again. */
  solvedBefore?: boolean;
  /** What an answered try earned, under its result. */
  earned?: PuzzleResultProps["earned"];
  hostFactory?: () => PracticeHost;
};

/** The solution one puzzle was asked for: the request, or the line it answered. */
type Asked = { puzzleId: string } & (Exclude<SolutionRequest, { kind: "idle" }> | { kind: "line"; log: Action[] });

export function PuzzleScreen({ puzzle, round, who, mode, ratedMode, heading, ownRating, next, onLeave, onAnswered, solvedBefore = false, earned, hostFactory }: PuzzleScreenProps): ReactElement {
  const attempts = useAttempt(who, mode, onAnswered);
  const { tried, send } = attempts;
  const [asked, setAsked] = useState<Asked | null>(null);
  const onPlayed = useCallback(
    (played: PuzzlePlayed): void => {
      // A new try drops the last failure, and leaves a request still out to answer.
      setAsked((current) => (current?.kind === "failed" ? null : current));
      send(puzzle.id, played);
    },
    [puzzle.id, send],
  );
  const onSolution = (): void => {
    const puzzleId = puzzle.id;
    setAsked({ puzzleId, kind: "loading" });
    // An answer is dropped once another puzzle's solution has been asked for.
    const settle = (next: Asked): void => {
      setAsked((current) => (current?.puzzleId === puzzleId ? next : current));
    };
    getSolution(puzzleId).then(
      (answer) => {
        settle({ puzzleId, kind: "line", log: answer.log });
      },
      (cause: unknown) => {
        settle({ puzzleId, kind: "failed", reason: readFailureOf(cause).message });
      },
    );
  };
  const here = asked !== null && asked.puzzleId === puzzle.id ? asked : null;
  const line = here?.kind === "line" ? here.log : null;
  const rated = tried?.sent.kind === "answered" ? tried.sent.answer.rating?.after : undefined;
  const mine = rated ?? ownRating;
  const counted = tried?.sent.kind === "answered" && tried.sent.answer.counted;
  // R8366002: the server shows a Hall of Fame puzzle's solution only once it is solved.
  const showsSolution = who === "account" && (mode !== "hall" || solvedBefore || counted);
  return (
    <LazyPuzzleBoard
      puzzle={puzzle}
      round={round}
      heading={heading}
      onPlayed={onPlayed}
      onLeave={onLeave}
      solution={line}
      onSolutionDone={() => setAsked(null)}
      hostFactory={hostFactory}
      matchStatus={
        <span className="puzzle-status">
          <strong>{t("{tier} puzzle", { tier: tierName(puzzle.tier) })}</strong>
          <span>{t("Rating {rating}", { rating: formatNumber(puzzle.rating) })}</span>
          {mine === null ? null : <span>{t("You {rating}", { rating: formatNumber(mine) })}</span>}
        </span>
      }
      result={({ reset, view }) =>
        tried === null || tried.puzzleId !== puzzle.id ? null : (
          <PuzzleResult
            tried={tried}
            who={who}
            mode={mode}
            ratedMode={ratedMode}
            onResend={attempts.resend}
            onAgain={reset}
            next={next}
            onSolution={showsSolution ? onSolution : undefined}
            solution={here === null || here.kind === "line" ? { kind: "idle" } : here}
            earned={earned}
            onView={view}
          />
        )
      }
    />
  );
}
