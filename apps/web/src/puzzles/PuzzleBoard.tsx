// A puzzle on the normal board (#8360), on the Assault fight's pattern: End turn reads Submit, the goal stands over
// the field, and the ⋯ menu holds Undo, Reset and what the screen adds. It draws one `usePuzzleGame`; what a
// finished turn came to is the screen's, passed in as `verdict`, so Infinite, the Daily puzzle and a Rush share it.

import { useMemo, type ReactElement, type ReactNode } from "react";

import type { ActionBody } from "@jackioh/shared";

import "../auth/tavern.css";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import Game from "../game/Game.tsx";
import type { ResultVerdict } from "../game/Result.tsx";
import { t } from "../i18n/i18n.ts";
import "../practice/practice.css";
import { PageTitle } from "../routes/PageTitle.tsx";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import "./puzzles.css";
import { puzzleTestid } from "./testids.ts";
import type { PuzzleGame } from "./usePuzzleGame.ts";
import { goalWords } from "./words.ts";

const NO_MOVES: readonly ActionBody[] = [];

export type PuzzleBoardProps = {
  game: PuzzleGame;
  goal: PuzzleGoal;
  /** The screen's name, its one `h1`, for a screen reader. */
  heading: string;
  /** The finished turn's word and why, and its ways on. */
  verdict: ResultVerdict;
  reason: string;
  actions: ReactNode;
  /** The screen's own rows of the ⋯ menu, after Undo and Reset. */
  controls?: ReactNode;
  /** Beside Submit: a Puzzle Rush's countdown. */
  clock?: ReactNode;
  /** The screen's own trouble, over the machine's. */
  problem?: string | null;
  /** The board's status line: the rating, a Rush's score. */
  status?: ReactNode;
};

/** A stage with no board on it: loading, a stop, or nothing to play. */
export function PuzzleStage({ children }: { children: ReactNode }): ReactElement {
  return (
    <div className="app-shell tavern one-screen practice practice--lobby">
      <div className="practice-stage">{children}</div>
    </div>
  );
}

export function PuzzleBoard({ game, goal, heading, verdict, reason, actions, controls, clock, status, problem = null }: PuzzleBoardProps): ReactElement {
  const { state, view, showingSolution, moves, act, undo, reset, restart, mountBoard, problem: refused } = game;
  const { defs, snapshot } = state;
  const lookup = useMemo(() => (defs === null ? null : lookupFromDefs(defs)), [defs]);

  if (state.phase === "failed") {
    return (
      <PuzzleStage>
        <PageTitle>{t("The puzzle stopped")}</PageTitle>
        <p className="notice" data-testid={puzzleTestid.failed} role="alert">
          {t(state.failure ?? "Something went wrong while the game was running.")}
        </p>
        <button type="button" className="practice-play button-primary" data-testid={puzzleTestid.retry} onClick={restart}>
          {t("Try again")}
        </button>
      </PuzzleStage>
    );
  }
  if (snapshot === null || view === null || lookup === null) {
    return (
      <PuzzleStage>
        <p className="practice-stage__status" data-testid={puzzleTestid.loading} role="status">
          {t("Laying out the puzzle…")}
        </p>
      </PuzzleStage>
    );
  }

  const untouched = moves === 0;
  return (
    <div className="app-shell app-shell--wide practice practice--game" data-testid={puzzleTestid.screen}>
      <h1 className="tutorial-sr-only">{heading}</h1>
      <div className="practice-board practice-table" ref={mountBoard}>
        <CatalogContext.Provider value={lookup}>
          <Game
            view={view}
            legal={showingSolution ? NO_MOVES : snapshot.legal}
            onAction={act}
            error={problem ?? refused ?? snapshot.error}
            forecast={snapshot.forecast}
            endTurnLabel={t("Submit")}
            // R8352001: a puzzle game refuses setAutoEndTurn, so the player's setting must not ask it to.
            autoEndTurn={false}
            showOfferDraw={false}
            showConcede={false}
            trackStats={false}
            wearCosmetics
            // R8360002: a shown solution's prompts are drawn and take no answer.
            replay={showingSolution}
            replayPrompt={showingSolution}
            turnClock={clock}
            matchStatus={status}
            matchStatusStays
            boardNotice={
              <p className="puzzle-goal" data-testid={puzzleTestid.goal} data-goal={goal.kind} role="note">
                <strong className="puzzle-goal__label">{showingSolution ? t("Solution") : t("Goal")}</strong>
                <span>{goalWords(goal)}</span>
              </p>
            }
            controlExtras={
              <>
                {showingSolution ? null : (
                  <button type="button" className="control" data-testid={puzzleTestid.undo} disabled={untouched} onClick={undo}>
                    {t("Undo")}
                  </button>
                )}
                <button type="button" className="control" data-testid={puzzleTestid.reset} disabled={untouched && !showingSolution} onClick={reset}>
                  {showingSolution ? t("Try it yourself") : t("Reset")}
                </button>
                {controls}
              </>
            }
            resultVerdict={verdict}
            resultReason={reason}
            resultActions={actions}
          />
        </CatalogContext.Provider>
      </div>
    </div>
  );
}
