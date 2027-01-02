// One Battlegrounds puzzle played for Infinite, the Daily or its Hall of Fame (R9974000, R9975002): the board, the try sent to the server, which alone
// judges it, its result with how many fights met the goal, and the solution once a try was answered.

import { useCallback, type ReactElement } from "react";

import { formatNumber, t } from "../i18n/i18n.ts";
import { getBgHallSolution, getBgSolution, sendBgAttempt, sendBgHallAttempt, type BgAttemptAnswer, type BgPuzzleShown } from "../net/battlegroundsPuzzles.ts";
import type { BgPlayed } from "./BgPuzzleBoard.tsx";
import { LazyBgPuzzleBoard } from "./LazyPuzzleBoard.tsx";
import { PuzzleResult } from "./PuzzleResult.tsx";
import type { PuzzlePlayProps } from "./sources.ts";
import { useAttempt } from "./useAttempt.ts";
import { useSolution } from "./useSolution.ts";
import { bgCountLine, tierName } from "./words.ts";

export function BgPuzzleScreen({ puzzle, round, who, mode, ratedMode, heading, ownRating, next, onLeave, onAnswered, solvedBefore = false, hint }: PuzzlePlayProps<BgPuzzleShown, BgAttemptAnswer>): ReactElement {
  const hall = mode === "hall";
  const ask = useCallback(
    (_id: string, { log, clientMs }: BgPlayed, key: string | null) => (hall ? sendBgHallAttempt(who, { puzzle, log, clientMs }) : sendBgAttempt(who, { puzzle, log, clientMs }, key)),
    [who, puzzle, hall],
  );
  const { tried, send, resend } = useAttempt(who, ask, onAnswered);
  const puzzleId = puzzle.id;
  const solution = useSolution(puzzleId, hall ? getBgHallSolution : getBgSolution);
  const triedHere = tried !== null && tried.puzzleId === puzzleId ? tried : null;
  const sent = triedHere?.sent ?? null;
  const answer = sent?.kind === "answered" ? sent.answer : null;
  const mine = answer?.rating?.after ?? ownRating;
  const { goal } = puzzle.puzzle;
  // As the card game's (R8366002): a Hall of Fame puzzle's only once it is solved.
  const showsSolution = who === "account" && (!hall || solvedBefore || answer?.verdict.solved === true);
  return (
    <LazyBgPuzzleBoard
      puzzle={puzzle}
      round={round}
      heading={heading}
      hint={hint}
      tried={triedHere}
      onPlayed={(played) => {
        solution.onTry();
        send(puzzleId, played);
      }}
      onLeave={onLeave}
      solution={solution.line}
      onSolutionDone={solution.putAway}
      matchStatus={
        <span className="puzzle-status">
          <strong>{t("{tier} puzzle", { tier: tierName(puzzle.tier) })}</strong>
          <span>{t("Rating {rating}", { rating: formatNumber(puzzle.rating) })}</span>
          {mine === null ? null : <span>{t("You {rating}", { rating: formatNumber(mine) })}</span>}
        </span>
      }
      result={({ reset, view }) =>
        sent === null ? null : (
          <PuzzleResult
            sent={sent}
            solved={answer?.verdict.solved ?? null}
            says={answer === null ? t("No fight has been fought for it yet.") : bgCountLine(goal, answer.verdict.met, answer.verdict.fights)}
            gone={
              hall
                ? t("The cards have changed since this puzzle was opened, so this try doesn't count. Open it again from the list.")
                : t("The cards have changed since this puzzle was made, so this try doesn't count. Go on to the next one.")
            }
            who={who}
            mode={mode}
            ratedMode={ratedMode}
            onResend={resend}
            onAgain={reset}
            next={next}
            onSolution={showsSolution ? solution.ask : undefined}
            solution={solution.request}
            onView={view}
          />
        )
      }
    />
  );
}
