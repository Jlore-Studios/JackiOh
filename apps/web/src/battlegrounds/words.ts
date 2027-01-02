// How the Battlegrounds pages print a figure (#9263).

import { formatNumber, t } from "../i18n/i18n.ts";

/** A share, 0 to 1, as whole percent. */
export function rateText(rate: number): string {
  return formatNumber(rate, { style: "percent", maximumFractionDigits: 0 });
}

const PLACE_DIGITS = 2;

export function placeText(place: number): string {
  return formatNumber(place, { minimumFractionDigits: PLACE_DIGITS, maximumFractionDigits: PLACE_DIGITS });
}

/** A player the leaderboard doesn't list yet: the season's games so far, and the ones to go (R9263000). */
export function seasonWords(games: number, needed: number): string {
  return t("Games this season: {games}. {needed} more to be on the leaderboard.", { games: formatNumber(games), needed: formatNumber(needed) });
}
