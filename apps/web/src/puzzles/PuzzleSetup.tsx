// The screen before a puzzle's board is drawn: `LazyPuzzleBoard` while the engine and the board download (R9337000),
// `PuzzleBoard` while its worker deals, so the hand-over changes nothing on screen. Its rules are in puzzles.css,
// since practice.css arrives with the board.

import type { ReactElement, ReactNode } from "react";

import { t } from "../i18n/i18n.ts";
import { puzzlesTestid } from "./testids.ts";
import "./puzzles.css";

export function SettingUpPuzzle(): ReactElement {
  return (
    <p className="puzzle-setup__status" role="status" data-testid={puzzlesTestid.loading}>
      {t("Setting up the puzzle…")}
    </p>
  );
}

export function PuzzleSetup({ matchStatus, turnClock, children }: { matchStatus?: ReactNode; turnClock?: ReactNode; children: ReactNode }): ReactElement {
  return (
    <div className="app-shell tavern one-screen puzzle-setup">
      <div className="one-screen__body puzzle-setup__stage">
        {children}
        {matchStatus}
        {turnClock}
      </div>
    </div>
  );
}
