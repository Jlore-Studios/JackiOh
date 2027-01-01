// One Battlegrounds puzzle played for Infinite or the Daily (R9974000): the board, the try sent to the server, which alone
// judges it, its result with how many fights met the goal, and the solution once a try was answered.

import { useCallback, useState, type ReactElement } from "react";

import type { BgAction } from "@jackioh/run";

import { formatNumber, t } from "../i18n/i18n.ts";
import { getBgSolution, sendBgAttempt, type BgAttemptAnswer, type BgPuzzleShown } from "../net/battlegroundsPuzzles.ts";
import { readFailureOf } from "../net/gate.ts";
import type { BgPlayed } from "./BgPuzzleBoard.tsx";
import { LazyBgPuzzleBoard } from "./LazyPuzzleBoard.tsx";
import { PuzzleResult, type SolutionRequest } from "./PuzzleResult.tsx";
import type { PuzzlePlayProps } from "./sources.ts";
import { useAttempt } from "./useAttempt.ts";
import { bgCountLine, tierName } from "./words.ts";

type Asked = { puzzleId: string } & (Exclude<SolutionRequest, { kind: "idle" }> | { kind: "line"; log: BgAction[] });

export function BgPuzzleScreen({ puzzle, round, who, mode, ratedMode, heading, ownRating, next, onLeave, onAnswered }: PuzzlePlayProps<BgPuzzleShown, BgAttemptAnswer>): ReactElement {
  const ask = useCallback((_id: string, { log, clientMs }: BgPlayed, key: string | null) => sendBgAttempt(who, { puzzle, log, clientMs }, key), [who, puzzle]);
  const { tried, send, resend } = useAttempt(who, ask, onAnswered);
  const [asked, setAsked] = useState<Asked | null>(null);
  const puzzleId = puzzle.id;
  const onSolution = (): void => {
    setAsked({ puzzleId, kind: "loading" });
    // An answer is dropped once another puzzle's solution has been asked for.
    const settle = (answered: Asked): void => {
      setAsked((current) => (current?.puzzleId === puzzleId ? answered : current));
    };
    getBgSolution(puzzleId).then(
      (log) => {
        settle({ puzzleId, kind: "line", log });
      },
      (cause: unknown) => {
        settle({ puzzleId, kind: "failed", reason: readFailureOf(cause).message });
      },
    );
  };
  const here = asked !== null && asked.puzzleId === puzzleId ? asked : null;
  const triedHere = tried !== null && tried.puzzleId === puzzleId ? tried : null;
  const sent = triedHere?.sent ?? null;
  const answer = sent?.kind === "answered" ? sent.answer : null;
  const mine = answer?.rating?.after ?? ownRating;
  const { goal } = puzzle.puzzle;
  return (
    <LazyBgPuzzleBoard
      puzzle={puzzle}
      round={round}
      heading={heading}
      tried={triedHere}
      onPlayed={(played) => {
        setAsked((current) => (current?.kind === "failed" ? null : current));
        send(puzzleId, played);
      }}
      onLeave={onLeave}
      solution={here?.kind === "line" ? here.log : null}
      onSolutionDone={() => {
        setAsked(null);
      }}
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
            gone={t("The cards have changed since this puzzle was made, so this try doesn't count. Go on to the next one.")}
            who={who}
            mode={mode}
            ratedMode={ratedMode}
            onResend={resend}
            onAgain={reset}
            next={next}
            onSolution={who === "account" ? onSolution : undefined}
            solution={here === null || here.kind === "line" ? { kind: "idle" } : here}
            onView={view}
          />
        )
      }
    />
  );
}
