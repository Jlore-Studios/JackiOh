// R639, R2777003: which practice games the player's own statistics count.

import type { Difficulty } from "@jackioh/engine/config";

import { PRACTICE_TALLY_DIFFICULTY } from "./config.ts";

export type TalliedSetup = {
  difficulty: Difficulty;
  lesson?: unknown;
  sandbox?: boolean;
};

/**
 * R639's, a tutorial lesson aside; R923000: no sandbox game; R2777003: only against Easy, the AI on a person's
 * resources, so no Medium or Hard game moves the player's win rates.
 */
export function talliesPractice(setup: TalliedSetup): boolean {
  return (
    setup.lesson === undefined &&
    setup.sandbox !== true &&
    setup.difficulty === PRACTICE_TALLY_DIFFICULTY
  );
}
