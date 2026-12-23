// The Puzzles screens' test ids (#8360); a spec imports them from here (`e2e/support/testids.ts`'s header).

import type { DailyState, PlayTier } from "../net/puzzles.ts";

export const puzzlesTestid = {
  hub: "puzzles-hub",
  rating: "puzzles-rating",
  ratingFailed: "puzzles-rating-failed",
  signIn: "puzzles-sign-in",
  tiers: "puzzles-tiers",
  infinite: "puzzles-infinite",
  rush: "puzzles-rush",
  daily: "puzzles-daily",
  dailyState: "puzzles-daily-state",
  streak: "puzzles-streak",
  hallOfFame: "puzzles-hall-of-fame",
  leaderboards: "puzzles-leaderboards",
} as const;

export function puzzleTierTestid(tier: PlayTier): string {
  return `puzzles-tier-${tier}`;
}

export const puzzleTestid = {
  screen: "puzzle-screen",
  loading: "puzzle-loading",
  failed: "puzzle-failed",
  retry: "puzzle-retry",
  none: "puzzle-none",
  goal: "puzzle-goal",
  undo: "puzzle-undo",
  reset: "puzzle-reset",
  solution: "puzzle-solution",
  leave: "puzzle-leave",
  problem: "puzzle-problem",
  /** The result panel's. */
  saving: "puzzle-saving",
  saveFailed: "puzzle-save-failed",
  saveRetry: "puzzle-save-retry",
  move: "puzzle-rating-move",
  note: "puzzle-note",
  guest: "puzzle-guest",
  next: "puzzle-next",
  again: "puzzle-again",
  resultSolution: "puzzle-result-solution",
  resultLeave: "puzzle-result-leave",
} as const;

export const puzzleDailyTestid = {
  screen: "puzzle-daily",
  streak: "puzzle-daily-streak",
  day: "puzzle-daily-day",
  nextIn: "puzzle-daily-next-in",
  newDay: "puzzle-daily-new-day",
  none: "puzzle-daily-none",
  archive: "puzzle-daily-archive",
  older: "puzzle-daily-older",
  newer: "puzzle-daily-newer",
  today: "puzzle-daily-today",
} as const;

export function puzzleDailyTierTestid(tier: PlayTier): string {
  return `puzzle-daily-${tier}`;
}

/** The mark on a tier's row, by state. */
export function puzzleDailyMarkTestid(tier: PlayTier, state: DailyState | "making" | "missing"): string {
  return `puzzle-daily-${tier}-${state}`;
}

export function puzzleArchiveDayTestid(day: string): string {
  return `puzzle-daily-day-${day}`;
}
