// The dungeon page's and device store's numbers (DR14 part D, #2705, rule 9). The run's own numbers
// are `crates/run`'s, read through `wasm/index.ts`; the client states none of them.

import { over } from "../breakpoints.ts";

/** DR14: the player's unlocks and Embers on this device. */
export const DUNGEON_PROGRESS_KEY = "jackioh.dungeon.progress";
/** DR14: the run in progress as its `RunFile`, replayed on load (B19). */
export const DUNGEON_RUN_KEY = "jackioh.dungeon.run";
/** DR14: every finished run's `RunRecord`, oldest first. */
export const DUNGEON_HISTORY_KEY = "jackioh.dungeon.history";
/** R4733000: a finished fight's held `fightOver`, until it is applied. */
export const DUNGEON_HELD_KEY = "jackioh.dungeon.held";

/** A record of another version reads as nothing stored. */
export const DUNGEON_STORAGE_VERSION = 1;

/** DR3: `RunUnlocks.level` counts from 1. */
export const DUNGEON_FIRST_LEVEL = 1;
/** DR3 */
export const DUNGEON_LEVEL_STEP = 1;

/** DR2: the day's first daily run is run number 1. */
export const DUNGEON_FIRST_RUN = 1;
/** DR2 */
export const DUNGEON_RUN_STEP = 1;

/** DR9: rows are shown counting from 1; the state counts from 0. */
export const DUNGEON_ROW_OFFSET = 1;

/** Never negative, whatever the clock did. */
export const DUNGEON_ELAPSED_MIN_MS = 0;

/**
 * R3502000: a run's time played before its first moment on screen; a run kept before the time played was kept
 * starts here.
 */
export const DUNGEON_ELAPSED_START_MS = 0;

/** B15: as `runDailySeed` reads it. */
export const DUNGEON_DATE_FORMAT = "YYYY-MM-DD";

/** #8946: the window the run's map draws its wide layout from; the wide map is 616 px at seven columns. */
export const MAP_WIDE_QUERY = over("narrow");
