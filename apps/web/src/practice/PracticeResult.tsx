// The end of a practice game (§9.9), from the human's `PlayerView` result alone (rule 7). It draws through
// `Dialog.tsx` (R3220000).

import type { CSSProperties, ReactElement } from "react";

import type { Difficulty } from "@jackioh/engine/config";
import type { PlayerId, PlayerView } from "@jackioh/shared";

import XpReveal from "../economy/XpReveal.tsx";
import { Dialog } from "../game/Dialog.tsx";
import { PRACTICE_FOE, resultReason } from "../game/gameOverWords.ts";
import { mainMenuAction } from "../game/MainMenuButton.tsx";
import { seatOutcome, type SeatOutcome } from "../game/outcome.ts";
import { t } from "../i18n/i18n.ts";
import { PRACTICE_RESULT_PARTICLES } from "./config.ts";
import { earningText, type PracticeEarning } from "./earning.ts";
import { practiceTestid } from "./testids.ts";
import { DIFFICULTY_LABEL, TierCrest } from "./Tier.tsx";
import "./practice.css";

export type PracticeOutcome = SeatOutcome;

type Result = NonNullable<PlayerView["result"]>;

/** R1843004: the AI's `fled` is a draw for the human. */
export function outcomeOf(result: Result, viewer: PlayerId): PracticeOutcome {
  return seatOutcome(result.winner, result.reason, viewer);
}

export const OUTCOME_TITLE: Readonly<Record<PracticeOutcome, string>> = {
  win: "Victory",
  loss: "Defeat",
  draw: "Draw",
};

type PracticeResultProps = {
  result: Result;
  viewer: PlayerId;
  difficulty: Difficulty;
  /** #10376: the mode's name, in the reader's words; Practice's when absent. */
  title?: string;
  onPlayAgain(): void;
  onChangeSetup(): void;
  /** #4742: the board's Menu control once the game is over. */
  onMenu(): void;
  onViewBoard(): void;
  /** R768000: the kept game's replay from step 0. */
  onWatchReplay?: () => void;
  /** R768000: the kept game's replay at its last step, for its last turn's GIF. */
  onShareLastTurn?: () => void;
  /** R1303000: what a server seed's game earned, or why not. #1664: a paid one plays its tracks and quests. */
  earning?: PracticeEarning;
  /** R1303000: re-sends a claim that never reached the server; its button shows only beside the unreachable line. */
  onRetryEarning?: () => void;
};

export function PracticeResult({
  result,
  viewer,
  difficulty,
  title,
  onPlayAgain,
  onChangeSetup,
  onMenu,
  onViewBoard,
  onWatchReplay,
  onShareLastTurn,
  earning,
  onRetryEarning,
}: PracticeResultProps): ReactElement {
  const outcome = outcomeOf(result, viewer);

  return (
    <Dialog
      role="dialog"
      testid={practiceTestid.result}
      className="practice-result"
      data={{ "data-outcome": outcome }}
      title={t(OUTCOME_TITLE[outcome])}
      description={t(resultReason(outcome, result.reason, result.winner, PRACTICE_FOE))}
      onClose={onViewBoard}
      header={
        <div className="practice-result__emblem" aria-hidden="true">
          <span className="practice-result__rays" />
          {/* Sparks burst from the crest on a Victory; embers drift off it on a Defeat. */}
          {outcome === "draw" ? null : (
            <span className="practice-result__particles">
              {Array.from({ length: PRACTICE_RESULT_PARTICLES }, (_unused, index) => (
                <i key={index} style={{ "--i": index, "--n": PRACTICE_RESULT_PARTICLES } as CSSProperties} />
              ))}
            </span>
          )}
          <TierCrest tier={difficulty} size="lg" />
        </div>
      }
      actions={[
        { label: t("Play again"), kind: "primary", onClick: onPlayAgain, testid: practiceTestid.playAgain },
        { label: t("Change setup"), kind: "secondary", onClick: onChangeSetup, testid: practiceTestid.changeSetup },
        mainMenuAction(onMenu, practiceTestid.mainMenu),
      ]}
      footer={
        <>
          {onWatchReplay === undefined && onShareLastTurn === undefined ? null : (
            <div className="practice-result__replay">
              {onWatchReplay === undefined ? null : (
                <button type="button" className="practice-result__secondary button-secondary" data-testid={practiceTestid.watchReplay} onClick={onWatchReplay}>
                  {t("Watch the replay")}
                </button>
              )}
              {onShareLastTurn === undefined ? null : (
                <button type="button" className="practice-result__secondary button-secondary" data-testid={practiceTestid.shareLastTurn} onClick={onShareLastTurn}>
                  {t("Share the last turn")}
                </button>
              )}
            </div>
          )}
          <button type="button" className="link-button practice-result__view" data-testid={practiceTestid.viewBoard} onClick={onViewBoard}>
            {t("View the board")}
          </button>
        </>
      }
    >
      <p className="practice-result__meta">{title ?? t("Practice")} · {t(DIFFICULTY_LABEL[difficulty])}</p>
      {earning === undefined ? null : (
        <>
          <p
            className="practice-result__meta"
            data-testid={practiceTestid.resultEarning}
            data-earning={earning.kind}
            {...(earning.kind === "refused" ? { "data-reason": earning.reason } : {})}
            role="status"
          >
            {earningText(earning)}
          </p>
          {earning.kind === "unreachable" && onRetryEarning !== undefined ? (
            <button type="button" className="practice-result__secondary button-secondary" data-testid={practiceTestid.resultEarningRetry} onClick={onRetryEarning}>
              {t("Try again")}
            </button>
          ) : null}
        </>
      )}
      {earning?.kind === "paid" ? (
        <XpReveal economy={{ tracks: earning.tracks ?? [], quests: earning.quests ?? [] }} />
      ) : null}
    </Dialog>
  );
}
