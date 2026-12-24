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
import { PuzzleBoard } from "./PuzzleBoard.tsx";
import { PuzzleResult, type PuzzleResultProps } from "./PuzzleResult.tsx";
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

export function PuzzleScreen({ puzzle, round, who, mode, ratedMode, heading, ownRating, next, onLeave, onAnswered, solvedBefore = false, earned, hostFactory }: PuzzleScreenProps): ReactElement {
  const attempts = useAttempt(who, mode, onAnswered);
  const { tried, send } = attempts;
  const [solution, setSolution] = useState<{ puzzleId: string; log: Action[] } | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const onPlayed = useCallback(
    (played: PuzzlePlayed): void => {
      setRefused(null);
      send(puzzle.id, played);
    },
    [puzzle.id, send],
  );
  const onSolution = (): void => {
    getSolution(puzzle.id).then(
      (answer) => {
        setSolution({ puzzleId: answer.puzzleId, log: answer.log });
      },
      (cause: unknown) => {
        setRefused(readFailureOf(cause).message);
      },
    );
  };
  const line = solution !== null && solution.puzzleId === puzzle.id ? solution.log : null;
  const rated = tried?.sent.kind === "answered" ? tried.sent.answer.rating?.after : undefined;
  const mine = rated ?? ownRating;
  const counted = tried?.sent.kind === "answered" && tried.sent.answer.counted;
  // R8366002: the server shows a Hall of Fame puzzle's solution only once it is solved.
  const showsSolution = who === "account" && (mode !== "hall" || solvedBefore || counted);
  return (
    <>
      <PuzzleBoard
        puzzle={puzzle}
        round={round}
        heading={heading}
        onPlayed={onPlayed}
        onLeave={onLeave}
        solution={line}
        onSolutionDone={() => setSolution(null)}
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
              earned={earned}
              onView={view}
            />
          )
        }
      />
      {refused === null ? null : (
        <p className="notice" role="alert">
          {t("The solution didn't load: {reason}", { reason: t(refused) })}
        </p>
      )}
    </>
  );
}
