// The one place-words rule for every board place a player reads (#8028): a lane, a pile, a hand
// or a hero reads the same in a picker's label and on the board's own label, so two wordings never
// read as two places. A leaf: it imports only `i18n` (and shared types), mirroring `countWords.ts`,
// so the game bundle pulls no picker.
//
// Each shape keeps its own literal keys, the side word included, so a language that orders the words
// otherwise translates the whole phrase (`zh-CN.json`). The side is the reader's seat ("you" for their
// own, "opponent" for the other's), never "Opponent's": the board's piles and hero were the outliers
// and the majority client seat word is "Enemy".
//
// An instance's place reads singular ("Your Unit, lane {lane}": the unit standing there) while its zone
// reads plural ("Your Units, lane {lane}": the zone itself), as the picker and `Zone.tsx` already did;
// a zone with no lane to name reads bare ("Lane {lane}"). Call at render: `t()` looks the language up
// per call, so a locale switch still shows. The keys stay the same ones each caller used before.

import type { Row } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";

/** Whose side of the board the reader is naming: their own, or the other's. */
export type PlaceSide = "you" | "opponent";

/** An instance's place on its side's unit row ("Your Unit, lane {lane}" / "Enemy Unit, lane {lane}"). */
export function unitPlace(side: PlaceSide, lane: number): string {
  const n = { lane: formatNumber(lane) };
  return side === "you" ? t("Your Unit, lane {lane}", n) : t("Enemy Unit, lane {lane}", n);
}

/** An instance's place on its side's backrow ("Your backrow, lane {lane}" / "Enemy backrow, lane {lane}"). */
export function backrowPlace(side: PlaceSide, lane: number): string {
  const n = { lane: formatNumber(lane) };
  return side === "you" ? t("Your backrow, lane {lane}", n) : t("Enemy backrow, lane {lane}", n);
}

/** A zone of a side's board ("Your Units, lane {lane}" / "Enemy backrow, lane {lane}", and so on). */
export function zonePlace(side: PlaceSide, row: Row, lane: number): string {
  const n = { lane: formatNumber(lane) };
  if (row === "units") return side === "you" ? t("Your Units, lane {lane}", n) : t("Enemy Units, lane {lane}", n);
  return side === "you" ? t("Your backrow, lane {lane}", n) : t("Enemy backrow, lane {lane}", n);
}

/** A side's row as a group header ("Your Units" / "Enemy backrow", and so on). */
export function rowGroup(side: PlaceSide, row: Row): string {
  if (row === "units") return side === "you" ? t("Your Units") : t("Enemy Units");
  return side === "you" ? t("Your backrow") : t("Enemy backrow");
}

/** A lane with no side to name ("Lane {lane}"), as a lane pick's lanes read. */
export function lanePlace(lane: number): string {
  return t("Lane {lane}", { lane: formatNumber(lane) });
}

/** A side's hand ("Your hand" / "Enemy hand"). */
export function handPlace(side: PlaceSide): string {
  return side === "you" ? t("Your hand") : t("Enemy hand");
}

/** R504, R434, R10443000: an empty hand's words, shared by the duel, the result and the shop. */
export const HAND_EMPTY_TEXT = "Hand empty";

/** A zone of a board the viewer only watches, which is neither theirs nor an enemy's (R9939000). */
export function watchedZonePlace(row: Row, lane: number): string {
  const n = { lane: formatNumber(lane) };
  return row === "units" ? t("Units, lane {lane}", n) : t("Backrow, lane {lane}", n);
}

/** The hand of a player the viewer only watches ("Player 3's hand"). */
export function watchedHandPlace(name: string): string {
  return t("{name}'s hand", { name });
}

/** A side's graveyard ("Your graveyard" / "Enemy graveyard"). */
export function graveyardPlace(side: PlaceSide): string {
  return side === "you" ? t("Your graveyard") : t("Enemy graveyard");
}

/** A side's exile ("Your exile" / "Enemy exile"). */
export function exilePlace(side: PlaceSide): string {
  return side === "you" ? t("Your exile") : t("Enemy exile");
}

/** A side's hero ("Your hero" / "Enemy hero"). */
export function heroPlace(side: PlaceSide): string {
  return side === "you" ? t("Your hero") : t("Enemy hero");
}
