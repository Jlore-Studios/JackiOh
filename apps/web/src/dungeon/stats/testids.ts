// The `/dungeon/stats` screen's `data-testid`s (DR9, DR14 part G, #2708), each prefixed `dungeon-`.

import type { RunStats } from "@jackioh/run";

export type DungeonLeaderboard = "deepest" | "curses" | "score" | "fastest";

export const dungeonStatsTestid = {
  root: "dungeon-stats",
  modeFilter: "dungeon-stats-mode",
  dailyFilter: "dungeon-stats-daily-only",
  /** No finished runs; role-less, the shared empty state carries the action. */
  noHistory: "dungeon-stats-no-history",
  /** Runs, but none match the filters; role="status". */
  noMatches: "dungeon-stats-no-matches",
  board: (board: DungeonLeaderboard): string => `dungeon-stats-board-${board}`,
  /** The fastest board, when matching runs exist but none was won; role="status". */
  noWins: "dungeon-stats-no-wins",
  /** Keyed by the record's original history index, so duplicate seeds stay distinct. */
  entry: (board: DungeonLeaderboard, index: number): string => `dungeon-stats-entry-${board}-${index}`,
  dialog: "dungeon-stats-dialog",
  dialogClose: "dungeon-stats-dialog-close",
  /** Seed, mode, date, outcome, rows, points, score, embers. */
  detailMeta: "dungeon-stats-detail-meta",
  detailTime: "dungeon-stats-detail-time",
  /** The curse list, or its no-curses line. */
  detailCurses: "dungeon-stats-detail-curses",
  stat: (field: keyof RunStats): string => `dungeon-stats-stat-${field}`,
} as const;
