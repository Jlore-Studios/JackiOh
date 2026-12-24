// A Rush run on the board (#8361): the puzzle dealt, the server's clock, the score and the strikes. Each Submit is sent
// at once and the next puzzle comes with the answer. Solo and battles share it; a battle adds the rival's score.

import type { Dispatch, ReactElement, ReactNode, SetStateAction } from "react";

import { RUSH_STRIKES } from "@jackioh/server-config";

import ConfirmLeaveMatch from "../game/ConfirmLeaveMatch.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import type { PracticeHost } from "../practice/host.ts";
import { PuzzleBoard } from "./PuzzleBoard.tsx";
import { RushClock } from "./RushClock.tsx";
import { puzzlesTestid } from "./testids.ts";
import type { RushPlay as Play } from "./useRushRun.ts";
import { tierName } from "./words.ts";

export function strikesText(strikes: number): string {
  return t("Strikes: {strikes} of {max}", { strikes: formatNumber(strikes), max: formatNumber(RUSH_STRIKES) });
}

/** R9110000: the question over a live run, for the move `useLeaveGuard` holds. */
export function LeaveQuestion({
  leaving,
  setLeaving,
  title,
  body,
}: {
  leaving: { leave: () => void } | null;
  setLeaving: Dispatch<SetStateAction<{ leave: () => void } | null>>;
  title: string;
  body: string;
}): ReactElement | null {
  if (leaving === null) return null;
  return (
    <ConfirmLeaveMatch
      title={title}
      body={body}
      testids={{ dialog: puzzlesTestid.leaveDialog, stay: puzzlesTestid.leaveStay, leave: puzzlesTestid.leaveConfirm }}
      onStay={() => {
        setLeaving(null);
      }}
      onLeave={() => {
        // Closed first: a held move may be a request that fails and leaves the player here.
        const go = leaving.leave;
        setLeaving(null);
        go();
      }}
    />
  );
}

export function RushPlay({
  play,
  heading,
  rival,
  onLeave,
  hostFactory,
}: {
  play: Play;
  heading: string;
  rival?: ReactNode;
  onLeave: () => void;
  hostFactory?: () => PracticeHost;
}): ReactElement | null {
  useLocale();
  const { run } = play;
  if (run === null || run.puzzle === null) return null;
  return (
    <PuzzleBoard
      puzzle={run.puzzle}
      round={play.deal}
      heading={heading}
      onPlayed={play.send}
      onLeave={onLeave}
      hostFactory={hostFactory}
      turnClock={<RushClock deadline={run.deadline} skew={play.skew} />}
      matchStatus={
        <span className="puzzle-status puzzle-status--rush">
          <strong data-testid={puzzlesTestid.rushScore}>{t("Solved: {score}", { score: formatNumber(run.score) })}</strong>
          <span data-testid={puzzlesTestid.rushStrikes}>{strikesText(run.strikes)}</span>
          <span>{t("{tier} puzzle", { tier: tierName(run.puzzle.tier) })}</span>
          {rival}
          <span role="status" data-testid={puzzlesTestid.rushLast}>
            {play.sending === "sending" ? t("Checking your solve…") : play.last === null ? "" : play.last === "solved" ? t("Last one solved.") : t("Last one missed: a strike.")}
          </span>
          {play.sending === "failed" ? (
            <span role="alert">
              {t("Your answer didn't reach us.")}{" "}
              <button type="button" className="button-primary" data-testid={puzzlesTestid.rushResend} onClick={play.resend}>
                {t("Send it again")}
              </button>
            </span>
          ) : null}
        </span>
      }
    />
  );
}
