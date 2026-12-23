// The Puzzles screens' client numbers (rule 9); the mode's own come from the server and the engine.

import type { PuzzleTier } from "../wire/generated/PuzzleTier.ts";

/** #8351: off until part 16 opens the mode; a dev or e2e build serves the route whatever this says. */
export let PUZZLES_OPEN = false;

export function setPuzzlesOpenForTests(open: boolean): void {
  PUZZLES_OPEN = open;
}

/** The tiers a player picks from, easiest first; the Hall of Fame's own is not one. */
export type PickedTier = Exclude<PuzzleTier, "hallOfFame">;
export const PICKED_TIERS: readonly PickedTier[] = ["easy", "medium", "hard"];

/** R8360002: past days the Daily puzzle's archive lists. */
export const PUZZLE_ARCHIVE_DAYS = 14;
/** R8357000: how often a day with a puzzle still being made is asked for again, and how many times. */
export const PUZZLE_DAILY_REREAD_MS = 5_000;
export const PUZZLE_DAILY_REREADS = 12;
/** The dialog waits this long after the board settles on a won or lost game, for Victory or Defeat to play. */
export const PUZZLE_RESULT_DELAY_MS = 2_600;
