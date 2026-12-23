// The Puzzles screens' client numbers (rule 9); the mode's own are the server's and `crates/run`'s.

/** Off until part 16 of #8351, with the server's `PUZZLES_OPEN` (R8356004); dev and e2e builds serve the screens anyway. */
export let PUZZLES_OPEN = false;

export function setPuzzlesOpenForTests(open: boolean): void {
  PUZZLES_OPEN = open;
}

/** #8360: whether this build draws the screens. Read at the call: Vite's config loader runs `net/head.ts` with no `import.meta.env`. */
export function puzzlesServed(): boolean {
  return PUZZLES_OPEN || import.meta.env.MODE !== "production";
}

/** R8360002: a shown solution's moves are at least this far apart, and each waits for the board to settle. */
export const PUZZLE_SOLUTION_STEP_MS = 900;

/** The Daily archive's days a page of its list holds. */
export const PUZZLE_ARCHIVE_DAYS = 7;

export const MS_PER_DAY = 86_400_000;
