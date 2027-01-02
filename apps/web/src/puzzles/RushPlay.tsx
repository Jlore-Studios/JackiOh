// A Rush run on the board (#8361): the puzzle dealt, the server's clock, the score and the strikes. Each Submit is sent
// at once and the next puzzle comes with the answer. Solo and battles share it; a battle adds the rival's score.

import type { ReactElement, ReactNode } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import type { PracticeHost } from "../practice/host.ts";
import { LazyPuzzleBoard } from "./LazyPuzzleBoard.tsx";
import { RushClock } from "./RushClock.tsx";
import { puzzlesTestid } from "./testids.ts";
import type { RushPlay as Play } from "./useRushRun.ts";
import { strikesText, tierName } from "./words.ts";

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
  if (run === null || run.puzzle === null || play.deadlineMono === null) return null;
  return (
    <LazyPuzzleBoard
      puzzle={run.puzzle}
      round={play.deal}
      heading={heading}
      onPlayed={play.send}
      onLeave={onLeave}
      hostFactory={hostFactory}
      turnClock={<RushClock deadline={play.deadlineMono} monotonic={play.monotonic} />}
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
          {play.sending === "undealt" ? (
            <span role="alert">
              {t("The next puzzle didn't load.")}{" "}
              <button type="button" className="button-primary" data-testid={puzzlesTestid.rushResend} onClick={play.resend}>
                {t("Try again")}
              </button>
            </span>
          ) : null}
        </span>
      }
    />
  );
}
