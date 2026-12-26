// R9218000: a line that waits on the player's numbers keeps its room. Not in config.ts, which vite.config.ts loads
// (static-pages.ts) where `@jackioh/server-config` does not resolve.

import { PUZZLE_PLAYER_START_RATING } from "@jackioh/server-config";

import type { OwnPuzzles } from "../net/puzzles.ts";

/** What a held line is drawn from, unseen, until the numbers arrive. */
export const OWN_STAND_IN: OwnPuzzles = {
  rating: PUZZLE_PLAYER_START_RATING,
  rated: 0,
  battleRating: PUZZLE_PLAYER_START_RATING,
  battleGames: 0,
  solved: { easy: 0, medium: 0, hard: 0 },
  dailies: { easy: 0, medium: 0, hard: 0 },
  rushBest: { easy: 0, medium: 0, hard: 0, mixed: 0 },
  streak: 0,
  hallSolved: 0,
};

/** The line's attributes: while `held`, it keeps its room, unseen and unread. */
export function heldLine(held: boolean, className?: string): { className: string | undefined; "aria-hidden": true | undefined } {
  return {
    className: held ? [className, "puzzles-held"].filter(Boolean).join(" ") : className,
    "aria-hidden": held ? true : undefined,
  };
}
