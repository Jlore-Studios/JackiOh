// A puzzle on the practice machine (§17.7): the config that starts it, and what a finished try hands its screen.

import type { Action, ActionBody } from "@jackioh/shared";

import { PRACTICE_DEFAULT_DIFFICULTY } from "../practice/config.ts";
import type { PracticeStartConfig, PuzzleReport } from "../practice/protocol.ts";
import { carriedVersions, catalogVersion } from "../wasm/index.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";

/** R9308000: whether this build has the cards a puzzle was made with, its own version or a carried one (R8355000). */
export function carriesPuzzle(puzzle: Puzzle): boolean {
  return puzzle.catalogVersion === catalogVersion() || carriedVersions().includes(puzzle.catalogVersion);
}

/** R8355000: the machine takes the seat and the seed from the position; these only fill the config's shape. */
export function puzzleConfig(puzzle: Puzzle): PracticeStartConfig {
  return { seed: puzzle.id, difficulty: PRACTICE_DEFAULT_DIFFICULTY, humanSeat: puzzle.position.active, deck: { kind: "random" }, puzzle };
}

/**
 * One finished try: the browser judge's verdict, the log it judged, how long the puzzle was on the board, and whether the
 * player's hero died, which ends a try at once.
 */
export type PuzzlePlayed = PuzzleReport & { clientMs: number; heroFell?: boolean };

/** A logged action as the board sends it, for playing a stored line. */
export function bodyOf(action: Action): ActionBody {
  const body: Record<string, unknown> = { ...action };
  delete body.playerId;
  delete body.nonce;
  return body as ActionBody;
}
