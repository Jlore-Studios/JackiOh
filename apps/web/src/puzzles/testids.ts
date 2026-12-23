// The Puzzles screens' `data-testid`s (#8360); a browser spec imports them from here (#5269).

import type { PickedTier } from "./config.ts";

export const puzzlesTestid = {
  hub: "puzzles-hub",
  infinite: "puzzles-infinite",
  daily: "puzzles-daily",
  rush: "puzzles-rush",
  hall: "puzzles-hall",
  leaderboards: "puzzles-leaderboards",
  rating: "puzzles-rating",
  streak: "puzzles-streak",
  tier: (tier: PickedTier): string => `puzzles-tier-${tier}`,
  /** The puzzle on the board. */
  board: "puzzle-board",
  loading: "puzzle-loading",
  failed: "puzzle-failed",
  retry: "puzzle-retry",
  goal: "puzzle-goal",
  undo: "puzzle-undo",
  reset: "puzzle-reset",
  leave: "puzzle-leave",
  solution: "puzzle-solution",
  solutionStep: "puzzle-solution-step",
  solutionDone: "puzzle-solution-done",
  noPuzzle: "puzzle-none",
  /** The verdict's dialog. */
  result: "puzzle-result",
  resultRating: "puzzle-result-rating",
  resultNote: "puzzle-result-note",
  resultResend: "puzzle-result-resend",
  resultView: "puzzle-result-view",
  openResult: "puzzle-open-result",
  next: "puzzle-next",
  again: "puzzle-again",
  /** The Daily puzzle's screen. */
  dailyScreen: "daily-puzzle",
  dailyTier: (tier: PickedTier): string => `daily-puzzle-${tier}`,
  dailyStreak: "daily-puzzle-streak",
  dailyPast: (day: string): string => `daily-puzzle-day-${day}`,
  dailyToday: "daily-puzzle-today",
  dailyNone: "daily-puzzle-none",
} as const;
