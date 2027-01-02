// The Puzzles screens' client numbers (rule 9); the mode's own come from the server and the engine.

import type { RushKind } from "../net/puzzles.ts";
import type { PuzzleTier } from "../wire/generated/PuzzleTier.ts";

/** #8351: whether players see the mode; a dev or e2e build serves the route whatever this says. */
export let PUZZLES_OPEN = true;

export function setPuzzlesOpenForTests(open: boolean): void {
  PUZZLES_OPEN = open;
}

/** The tiers a player picks from, easiest first; the Hall of Fame's own is not one. */
export type PickedTier = Exclude<PuzzleTier, "hallOfFame">;
export const PICKED_TIERS: readonly PickedTier[] = ["easy", "medium", "hard"];
/** R9113000: where this device keeps the difficulty last picked. */
export const PUZZLE_TIER_KEY = "jackioh.puzzles.tier";

/** R9974001: whose puzzles. */
export type PuzzleGame = "cards" | "battlegrounds";
/** R9974001: where this device keeps which game's puzzles were last picked. */
export const PUZZLE_GAME_KEY = "jackioh.puzzles.game";

/** R8360002: past days the Daily puzzle's archive lists. */
export const PUZZLE_ARCHIVE_DAYS = 14;
/** R8357000: how often a day with a puzzle still being made is asked for again, and how many times. */
export const PUZZLE_DAILY_REREAD_MS = 5_000;
export const PUZZLE_DAILY_REREADS = 12;
/** The dialog waits this long after the board settles on a won or lost game, for Victory or Defeat to play. */
export const PUZZLE_RESULT_DELAY_MS = 2_600;
/** R9269002: how long a board that Submit solves rests after its last effect, before it submits itself. */
export const PUZZLE_SUBMIT_BEAT_MS = 350;
/** R9269003: the dialog waits this long on a solved Submit, for the execution to play. */
export const PUZZLE_EXECUTION_MS = 2_800;

/** The tiers of a Puzzle Rush, in its picker's order; Mixed is a battle's too. */
export const RUSH_KINDS: readonly RushKind[] = ["easy", "medium", "hard", "mixed"];
/** How often a Rush's countdown redraws. */
export const RUSH_TICK_MS = 1_000;
/** The clock turns urgent with this much left. */
export const RUSH_URGENT_MS = 30_000;
/** R8361000: past the server's grace, before a run whose time is up is read for its end. */
export const RUSH_SETTLE_MARGIN_MS = 500;
/** How often a run with no puzzle to play is read again. */
export const RUSH_REREAD_MS = 2_000;
