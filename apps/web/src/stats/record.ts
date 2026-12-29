// R639, R1584000: what "Your table" draws before its showcase: the record in words, and which cards a stat may name.
// The front screen's entry chunk holds this; the showcase's stats (`showcase.ts`) load with its stage (#3499).

import { currentCatalog } from "../game/currentCatalog.ts";
import { recordGamesWord } from "../game/countWords.ts";
import { formatNumber, t, type Params } from "../i18n/i18n.ts";
import { winPercent, type PlayerStats } from "./model.ts";

/** R711000: a line's counts, grouped as every other amount the client prints; strings pass as they are. */
export function grouped(params: Params): Params {
  return Object.fromEntries(Object.entries(params).map(([name, value]) => [name, typeof value === "number" ? formatNumber(value) : value]));
}

/** R1743000: a stat's card is one the catalog holds, and never a token. A call reads the catalog, never the import (#4180). */
export function showable(id: string): boolean {
  const def = currentCatalog().cards[id];
  return def !== undefined && !def.token;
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
