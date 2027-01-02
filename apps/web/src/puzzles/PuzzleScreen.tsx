// One puzzle played for Infinite, the Daily or the Hall of Fame (#8360, #8366): the board, the try sent to the server, its result, and the
// solution once a try was answered (R8356001: asking for it ends what that puzzle can count for).

import { useCallback, useState, type ReactElement, type ReactNode } from "react";

import type { Action } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { readFailureOf } from "../net/gate.ts";
import { getSolution, sendAttempt, type AttemptAnswer, type AttemptMode } from "../net/puzzles.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzlePlayed } from "./game.ts";
import { LazyPuzzleBoard } from "./LazyPuzzleBoard.tsx";
import { PuzzleResult, type SolutionRequest } from "./PuzzleResult.tsx";
import type { PuzzlePlayProps } from "./sources.ts";
import { useAttempt } from "./useAttempt.ts";
import { tierName } from "./words.ts";

export type PuzzleScreenProps = Omit<PuzzlePlayProps<Puzzle, AttemptAnswer>, "mode"> & {
  mode: AttemptMode;
  /** R8366002: a Hall of Fame puzzle solved before, whose solution is shown again. */
  solvedBefore?: boolean;
  /** What an answered try earned, under its result. */
  earned?: (answer: AttemptAnswer) => ReactNode;
};

/** The solution one puzzle was asked for: the request, or the line it answered. */
type Asked = { puzzleId: string } & (Exclude<SolutionRequest, { kind: "idle" }> | { kind: "line"; log: Action[] });

export function PuzzleScreen({ puzzle, round, who, mode, ratedMode, heading, ownRating, next, onLeave, onAnswered, solvedBefore = false, earned, hostFactory }: PuzzleScreenProps): ReactElement {
  const ask = useCallback(
    (puzzleId: string, { log, clientMs }: PuzzlePlayed, key: string | null) => sendAttempt(who, { puzzleId, mode, log, clientMs }, key),
    [who, mode],
  );
  const attempts = useAttempt(who, ask, onAnswered);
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
  const answer = tried?.sent.kind === "answered" ? tried.sent.answer : null;
  // The server's verdict is the one that counts, once it is in.
  const solved = (answer ?? tried?.played)?.verdict.solved === true;
  const line = here?.kind === "line" ? here.log : null;
  const mine = answer?.rating?.after ?? ownRating;
  const counted = answer?.counted === true;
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
            sent={tried.sent}
            solved={solved}
            says={
              solved
                ? t("You met the goal.")
                : tried.played.heroFell === true
                  ? t("Your hero died, so the try ended there. Try another line of play.")
                  : t("The goal wasn't met. Try another line of play.")
            }
            gone={t("This puzzle was just retired, so this try doesn't count. Go on to the next one.")}
            who={who}
            mode={mode}
            ratedMode={ratedMode}
            onResend={attempts.resend}
            onAgain={reset}
            next={next}
            onSolution={showsSolution ? onSolution : undefined}
            solution={here === null || here.kind === "line" ? { kind: "idle" } : here}
            earned={answer === null ? null : earned?.(answer)}
            onView={view}
          />
        )
      }
    />
  );
}
