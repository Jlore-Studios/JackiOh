// The end of one try at a puzzle (#8360): solved or not, what it did to the ratings (§17.9), and the ways on.

import type { ReactElement } from "react";

import { Dialog, type DialogAction } from "../game/Dialog.tsx";
import { formatNumber, t, together } from "../i18n/i18n.ts";
import type { AttemptAnswer, AttemptMode, Puzzler, RatingMove } from "../net/puzzles.ts";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlesTestid } from "./testids.ts";
import type { Tried } from "./useAttempt.ts";

function signed(value: number): string {
  return formatNumber(value, { signDisplay: "exceptZero" });
}

export function moveLine(label: string, move: RatingMove): string {
  return t("{label}: {before} to {after} ({change})", {
    label,
    before: formatNumber(move.before),
    after: formatNumber(move.after),
    change: signed(move.after - move.before),
  });
}

/** Why an answered try moved no rating, or null when it did. */
function unratedNote(answer: AttemptAnswer, mode: AttemptMode, ratedMode: boolean): string | null {
  if (answer.rated) return null;
  if (mode === "hall") return answer.tooFast && answer.verdict.solved ? t("That was faster than we can count. Solve it again to keep it.") : null;
  if (answer.tooFast) return t("That was faster than we can count, so it moved no rating.");
  return ratedMode ? t("Only your first try at a puzzle moves your rating.") : t("This puzzle moves no rating.");
}

/** Where the request "Show the solution" sends stands; `reason` is the server's refusal, untranslated. */
export type SolutionRequest = { kind: "idle" } | { kind: "loading" } | { kind: "failed"; reason: string };

export type PuzzleResultProps = {
  tried: Tried;
  who: Puzzler;
  mode: AttemptMode;
  /** Whether a first try here is a rated one: not on a past day. */
  ratedMode: boolean;
  onResend: () => void;
  onAgain: () => void;
  next: { label: string; onClick: () => void; busy?: boolean };
  /** Absent where there is none to show: a guest's try, or a Hall of Fame puzzle not solved yet. */
  onSolution?: () => void;
  solution: SolutionRequest;
  onView: () => void;
  earned?: (answer: AttemptAnswer) => ReactElement | null;
};

export function PuzzleResult({ tried, who, mode, ratedMode, onResend, onAgain, next, onSolution, solution, onView, earned }: PuzzleResultProps): ReactElement {
  const answer = tried.sent.kind === "answered" ? tried.sent.answer : null;
  // The server's verdict is the one that counts, once it is in.
  const solved = (answer?.verdict ?? tried.played.verdict).solved;
  const again: DialogAction = { label: t("Try again"), kind: solved ? "secondary" : "primary", onClick: onAgain, testid: puzzlesTestid.again };
  const onward: DialogAction = { label: next.label, kind: solved ? "primary" : "secondary", onClick: next.onClick, testid: puzzlesTestid.next, busy: next.busy };
  const note = answer === null || who === "guest" ? null : unratedNote(answer, mode, ratedMode);
  const loading = solution.kind === "loading";
  return (
    <Dialog
      role="dialog"
      testid={puzzlesTestid.result}
      className="puzzle-result"
      data={{ "data-solved": solved ? "true" : "false", "data-sent": tried.sent.kind }}
      title={solved ? t("Solved!") : t("Not solved")}
      description={
        solved
          ? t("You met the goal.")
          : tried.played.heroFell === true
            ? t("Your hero died, so the try ended there. Try another line of play.")
            : t("The goal wasn't met. Try another line of play.")
      }
      onClose={onView}
      actions={solved ? [onward, again] : [again, onward]}
      footer={
        <>
          {onSolution === undefined || answer === null ? null : (
            <>
              <button
                type="button"
                className="link-button"
                data-testid={puzzlesTestid.solution}
                disabled={loading}
                aria-busy={loading ? true : undefined}
                onClick={onSolution}
              >
                {t("Show the solution")}
              </button>
              {solution.kind !== "failed" ? null : (
                <p className="notice" role="alert">
                  {t("The solution didn't load: {reason}", { reason: t(solution.reason) })}
                </p>
              )}
            </>
          )}
          <button type="button" className="link-button" data-testid={puzzlesTestid.resultView} onClick={onView}>
            {t("View the board")}
          </button>
        </>
      }
    >
      {who === "guest" ? (
        <SignInFirst testId={puzzlesTestid.resultNote} why={together(mode === "hall" ? "{signIn} to keep your solves." : "{signIn} to keep a puzzle rating.", "Sign in")} />
      ) : tried.sent.kind === "sending" ? (
        <p role="status">{t("Checking your solve…")}</p>
      ) : tried.sent.kind === "failed" ? (
        <>
          <p role="alert" data-testid={puzzlesTestid.resultNote}>
            {tried.sent.failure.status === 409
              ? t("This puzzle was just retired, so this try doesn't count. Go on to the next one.")
              : t("This try didn't reach us, so it doesn't count yet.")}
          </p>
          {tried.sent.failure.status === 409 ? null : (
            <button type="button" className="button-secondary" data-testid={puzzlesTestid.resultResend} onClick={onResend}>
              {t("Send it again")}
            </button>
          )}
        </>
      ) : (
        <>
          {answer?.rating == null ? null : <p data-testid={puzzlesTestid.resultRating}>{moveLine(t("Your puzzle rating"), answer.rating)}</p>}
          {answer?.puzzleRating == null ? null : <p>{moveLine(t("This puzzle's rating"), answer.puzzleRating)}</p>}
          {note === null ? null : <p data-testid={puzzlesTestid.resultNote}>{note}</p>}
          {answer === null ? null : earned?.(answer)}
        </>
      )}
    </Dialog>
  );
}
