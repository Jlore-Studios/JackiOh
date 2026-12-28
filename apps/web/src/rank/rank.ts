// A visible rank in a player's words (§9.12, R612); the hidden rating never reaches the client. Every
// screen shares these words; `RankCrest.tsx` draws the crests (#1650).

import { formatNumber, joined, t } from "../i18n/i18n.ts";
import type { GrapeTier, PeakBadge, VisibleRank } from "../net/api.ts";

export function tierName(tier: VisibleRank["tier"] | GrapeTier): string {
  switch (tier) {
    case "raisin":
      return t("Raisin");
    case "rotten":
      return t("Rotten Grape");
    case "normal":
      return t("Normal Grape");
    case "large":
      return t("Large Grape");
    case "golden":
      return t("Golden Grape");
    case "mythic":
      return t("Mythic Grape");
    case "jlorious":
      return t("Jlorious");
  }
}

/** For a phone's rank line (no "Grape"). */
export function tierShortName(tier: VisibleRank["tier"] | GrapeTier): string {
  switch (tier) {
    case "raisin":
      return t("Raisin");
    case "rotten":
      return t("Rotten");
    case "normal":
      return t("Normal");
    case "large":
      return t("Large");
    case "golden":
      return t("Golden");
    case "mythic":
      return t("Mythic");
    case "jlorious":
      return t("Jlorious");
  }
}

/** 3 at the bottom, 1 at the top. */
export function divisionNumeral(division: number): string {
  switch (division) {
    case 3:
      return "III";
    case 2:
      return "II";
    case 1:
      return "I";
    default:
      return String(division);
  }
}

export function rankWords(rank: VisibleRank): string {
  if (rank.tier === "raisin") {
    return t("Raisin · {played}/{games} placements", {
      played: formatNumber(rank.placementsPlayed),
      games: formatNumber(rank.placementGames),
    });
  }
  if (rank.tier === "jlorious") return t("Jlorious #{position}", { position: formatNumber(rank.position) });
  return t("{tier} {division} · {pips}/{total} pips", {
    tier: tierName(rank.tier),
    division: divisionNumeral(rank.division),
    pips: formatNumber(rank.pips),
    total: formatNumber(rank.pipsPerDivision),
  });
}

/** The words beside a crest (#1650), which draws the pips, placements and position. */
export function rankCaption(rank: VisibleRank | PeakBadge): string {
  if (rank.tier === "raisin" || rank.tier === "jlorious") return tierName(rank.tier);
  return joined([tierName(rank.tier), divisionNumeral(rank.division)], " ");
}

export function rankShortWords(rank: VisibleRank): string {
  if (rank.tier === "raisin" || rank.tier === "jlorious") return tierShortName(rank.tier);
  return `${tierShortName(rank.tier)} ${divisionNumeral(rank.division)}`;
}

/** The profile's badge (R607). */
export function badgeWords(badge: PeakBadge): string {
  if (badge.tier === "jlorious") return `${t("Jlorious #{position}", { position: formatNumber(badge.position) })} · ${badge.seasonId}`;
  return `${tierName(badge.tier)} ${divisionNumeral(badge.division)} · ${badge.seasonId}`;
}
