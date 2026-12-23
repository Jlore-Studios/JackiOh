// One puzzle of Infinite or the Daily puzzle, from the board to its verdict (#8360, R8360002). The verdict is the
// judge's on the machine; a signed-in player's Submit goes to the server, which judges it again and rates it, and its
// answer stands over the machine's. A guest's stays in the browser.

import { useCallback, useEffect, useRef, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { OnceRevealed, type ResultVerdict } from "../game/Result.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { ApiRequestError } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getPuzzleSolution, postPuzzleAttempt, type PuzzleAttempt, type PuzzleAttemptMode } from "../net/puzzles.ts";
import type { PracticePacing } from "../practice/config.ts";
import type { PuzzleReport } from "../practice/controller.ts";
import type { PracticeHost } from "../practice/host.ts";
import { followInApp } from "../routes/nav.tsx";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import { PuzzleBoard } from "./PuzzleBoard.tsx";
import { RatingMove } from "./RatingMove.tsx";
import { puzzleTestid } from "./testids.ts";
import { usePuzzleGame } from "./usePuzzleGame.ts";
import { goalWords } from "./words.ts";

/** The server's answer for a puzzle taken out of play (§17.6). */
const RETIRED_STATUS = 409;

export type PuzzleScreenProps = {
  puzzle: Puzzle;
  mode: PuzzleAttemptMode;
  /** The screen's name, for a screen reader. */
  heading: string;
  /** Whether an attempt is kept: an active account's is, a guest's is not (R8356004). */
  signedIn: boolean;
  /** The player tried this puzzle before today's visit, so its solution is already theirs to see. */
  attempted?: boolean;
  /** Why this puzzle rates nobody, where it never does (a past Daily puzzle, R8357002). */
  unrated?: string;
  /** Where Back to puzzles goes. */
  back: string;
  next?: { label: string; onNext: () => void };
  /** The server took an attempt. */
  onAttempt?: (attempt: PuzzleAttempt) => void;
  hostFactory?: () => PracticeHost;
  pacing?: PracticePacing;
};

type Sent = { report: PuzzleReport } & (
  | { kind: "saving" }
  | { kind: "saved"; attempt: PuzzleAttempt }
  | { kind: "retired" }
  | { kind: "failed"; failure: ReadFailure; retry: () => void }
);

export function PuzzleScreen({
  puzzle,
  mode,
  heading,
  signedIn,
  attempted = false,
  unrated,
  back,
  next,
  onAttempt,
  hostFactory,
  pacing,
}: PuzzleScreenProps): ReactElement {
  useLocale();
  const game = usePuzzleGame({ puzzle, hostFactory, pacing });
  const { report, elapsedMs, showSolution } = game;
  const [sent, setSent] = useState<Sent | null>(null);
  const [tried, setTried] = useState(attempted);
  const [solutionSeen, setSolutionSeen] = useState(false);
  // Said of the board it was asked on, so the player's next move clears it.
  const { snapshot } = game.state;
  const [refused, setRefused] = useState<{ snapshot: typeof snapshot; text: string } | null>(null);
  const trouble = refused !== null && refused.snapshot === snapshot ? refused.text : null;

  const puzzleId = puzzle.id;
  const send = useCallback(
    (report: PuzzleReport, clientMs: number): void => {
      const settle = (now: Sent): void => {
        setSent((held) => (held?.report === report ? now : held));
      };
      const post = (): void => {
        setSent({ report, kind: "saving" });
        postPuzzleAttempt({ puzzleId, mode, log: report.log, clientMs }).then(
          (attempt) => {
            setTried(true);
            settle({ report, kind: "saved", attempt });
            onAttempt?.(attempt);
          },
          (cause: unknown) => {
            if (cause instanceof ApiRequestError && cause.status === RETIRED_STATUS) settle({ report, kind: "retired" });
            else settle({ report, kind: "failed", failure: readFailureOf(cause), retry: post });
          },
        );
      };
      post();
    },
    [puzzleId, mode, onAttempt],
  );
  // One attempt a finished turn, however often the effect runs.
  const sentFor = useRef<PuzzleReport | null>(null);
  useEffect(() => {
    if (!signedIn || report === null || sentFor.current === report) return;
    sentFor.current = report;
    send(report, elapsedMs());
  }, [signedIn, report, send, elapsedMs]);

  const onShowSolution = useCallback((): void => {
    setRefused(null);
    getPuzzleSolution(puzzleId).then(
      (solution) => {
        setSolutionSeen(true);
        showSolution(solution.log);
      },
      (cause: unknown) => {
        setRefused({ snapshot, text: messageOf(cause) });
      },
    );
  }, [puzzleId, showSolution, snapshot]);

  const current = sent !== null && sent.report === report ? sent : null;
  const judged = current?.kind === "saved" ? current.attempt.verdict : (report?.verdict ?? null);
  const goal = goalWords(puzzle.goal);

  let verdict: ResultVerdict;
  let reason: string;
  if (game.showingSolution) {
    verdict = { outcome: "draw", word: t("Solution") };
    reason = t("That is one way to do it.");
  } else if (judged === null) {
    verdict = { outcome: "draw", word: t("Submitted") };
    reason = t("Checking your turn…");
  } else if (judged.solved) {
    verdict = { outcome: "win", word: t("Solved") };
    reason = t("Goal met: {goal}", { goal });
  } else {
    verdict = { outcome: "loss", word: t("Not solved") };
    reason = t("Goal missed: {goal}", { goal });
  }

  const nextButton = (primary: boolean): ReactElement | null =>
    next === undefined ? null : (
      <button type="button" className={primary ? "button-primary" : undefined} autoFocus={primary} data-testid={puzzleTestid.next} onClick={next.onNext}>
        {next.label}
      </button>
    );
  const againButton = (primary: boolean): ReactElement => (
    <button type="button" className={primary ? "button-primary" : undefined} autoFocus={primary} data-testid={puzzleTestid.again} onClick={game.reset}>
      {game.showingSolution ? t("Try it yourself") : t("Try again")}
    </button>
  );
  const nextFirst = next !== undefined && (game.showingSolution || judged?.solved === true || current?.kind === "retired");
  const canShowSolution = signedIn && tried && !game.showingSolution;

  const outcomeNotes = game.showingSolution ? null : !signedIn ? (
    <p className="result-overlay__note" data-testid={puzzleTestid.guest}>
      <a href={paths.login} onClick={followInApp(paths.login)}>
        {t("Sign in to keep a rating")}
      </a>
    </p>
  ) : current?.kind === "saving" ? (
    <p className="result-overlay__note" data-testid={puzzleTestid.saving} role="status">
      {t("Saving your attempt…")}
    </p>
  ) : current?.kind === "retired" ? (
    <p className="result-overlay__note" data-testid={puzzleTestid.note}>
      {t("We took this puzzle out of play, so this attempt isn't kept.")}
    </p>
  ) : current?.kind === "failed" ? (
    <LoadFailed
      compact
      alert
      what={t("Your attempt wasn't saved.")}
      failure={current.failure}
      onRetry={current.retry}
      testId={puzzleTestid.saveFailed}
      retryTestId={puzzleTestid.saveRetry}
    />
  ) : current?.kind === "saved" ? (
    current.attempt.rating !== null ? (
      <RatingMove move={current.attempt.rating} />
    ) : (
      <p className="result-overlay__note" data-testid={puzzleTestid.note}>
        {current.attempt.tooFast
          ? t("That was too quick to count, so your rating didn't move.")
          : (unrated ?? t("Only your first try at a puzzle moves your rating."))}
      </p>
    )
  ) : null;

  const actions = (
    <OnceRevealed>
      {outcomeNotes}
      {trouble === null ? null : (
        <p className="result-overlay__note" role="alert" data-testid={puzzleTestid.problem}>
          {t(trouble)}
        </p>
      )}
      {judged === null && !game.showingSolution ? null : (
        <>
          {nextFirst ? nextButton(true) : againButton(true)}
          {nextFirst ? againButton(false) : nextButton(false)}
          {canShowSolution ? (
            <button type="button" data-testid={puzzleTestid.resultSolution} onClick={onShowSolution}>
              {t("Show solution")}
            </button>
          ) : null}
        </>
      )}
      <button type="button" data-testid={puzzleTestid.resultLeave} onClick={() => navigate(back)}>
        {t("Back to puzzles")}
      </button>
      {canShowSolution && judged !== null && !judged.solved && !solutionSeen ? (
        <p className="result-overlay__note">{t("Once you've seen the solution, solving this puzzle no longer counts.")}</p>
      ) : null}
    </OnceRevealed>
  );

  return (
    <PuzzleBoard
      game={game}
      goal={puzzle.goal}
      heading={heading}
      verdict={verdict}
      reason={reason}
      actions={actions}
      problem={trouble}
      controls={
        <>
          {canShowSolution ? (
            <button type="button" className="control" data-testid={puzzleTestid.solution} onClick={onShowSolution}>
              {t("Show solution")}
            </button>
          ) : null}
          <button type="button" className="control" data-testid={puzzleTestid.leave} onClick={() => navigate(back)}>
            {t("Back to puzzles")}
          </button>
        </>
      }
    />
  );
}
