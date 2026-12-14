// A dungeon run's fight screen's numbers (DR14 part E, #2706, rule 9).

import type { Difficulty } from "@jackioh/engine/config";

import { MS_PER_SECOND } from "../../game/clockConstants.ts";

/** B24: the timer shows whole seconds. */
export const FIGHT_TIMER_TICK_MS = MS_PER_SECOND;

/** R2706000: `PracticeStartConfig` needs one, but nothing reads it with `run`; Easy is the run's base (DR5). */
export const FIGHT_DIFFICULTY: Difficulty = "easy";
