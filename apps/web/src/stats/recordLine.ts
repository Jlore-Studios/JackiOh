// The record under "Your table" (R639), apart from showcase.ts: the front screen words it at once, and the sixty-odd
// stats' code loads after it (#3499).

import { recordGamesWord } from "../game/countWords.ts";
import { formatNumber, t, type Params } from "../i18n/i18n.ts";
import { winPercent, type PlayerStats } from "./model.ts";

/** R711000: a line's counts, grouped as every other amount the client prints; strings pass as they are. */
export function grouped(params: Params): Params {
  return Object.fromEntries(Object.entries(params).map(([name, value]) => [name, typeof value === "number" ? formatNumber(value) : value]));
}

export function recordLine(stats: PlayerStats): string {
  const percent = winPercent(stats);
  const games = recordGamesWord(stats.games);
  const counts = { games, ...grouped({ won: stats.wins, lost: stats.losses, drawn: stats.draws, percent: percent ?? 0 }) };
  if (stats.draws > 0) {
    return percent === null
      ? t("{games}: {won} won, {lost} lost, {drawn} drawn", counts)
      : t("{games}: {won} won, {lost} lost, {drawn} drawn ({percent}% won)", counts);
  }
  return percent === null
    ? t("{games}: {won} won, {lost} lost", counts)
    : t("{games}: {won} won, {lost} lost ({percent}% won)", counts);
}
