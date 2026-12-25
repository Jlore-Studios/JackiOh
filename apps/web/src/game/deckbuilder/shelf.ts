// R630's shelf, the cards the Card Almanac shows, kept apart from `filters.ts` (which imports the
// client's aliases) so the build's static `/almanac` page (`apps/web/static-pages.ts`) lists exactly
// the cards the page does, from one rule.

import { paths } from "../../net/navigate.ts";
import { SHIPPED_SETS, type SetName } from "../../wire/catalog.ts";
import { GLITCH_DEF_ID } from "../../wire/engineConfig.ts";

/** §8.13: the single-player set the Almanac can show beside the sets that ship. */
export const ASSAULT_SET: SetName = "Infinite Assault";

/**
 * R5131000: every set the Almanac can show, in its order: the sets that ship (R1380, R1420), then the Infinite Assault's
 * (§8.13), a single-player set whose cards its enemies play. Boss and Boss-X, the other single-player sets, stay off.
 * The deck builder's sets are still `SHIPPED_SETS` alone, since no deck holds a single-player card (R1846001).
 */
export const ALMANAC_SETS: readonly SetName[] = [...SHIPPED_SETS, ASSAULT_SET];

/** R8851002: the sets the Almanac shows with its Infinite Assault switch on or off. */
export function almanacSets(assault: boolean): readonly SetName[] {
  return assault ? ALMANAC_SETS : SHIPPED_SETS;
}

/** R1420, R5131000: whether the Almanac can show a set's cards. */
export function almanacShows(set: SetName): boolean {
  return ALMANAC_SETS.includes(set);
}

/**
 * Every catalog id but Glitch's (R674) and those of a set the Almanac does not show (R1420, R5131000), in catalog order;
 * the Infinite Assault's only with `assault` (R8851002).
 */
export function almanacShelf(cards: Readonly<Record<string, { readonly set: SetName }>>, assault: boolean): string[] {
  const sets = almanacSets(assault);
  return Object.keys(cards).filter((id) => {
    const def = cards[id];
    return def !== undefined && id !== GLITCH_DEF_ID && sets.includes(def.set);
  });
}

/** R9231000: whether a card has a page of its own at `/almanac/<id>`: the cards `almanacShelf(cards, false)` lists. */
export function hasCardPage(def: { readonly id: string; readonly set: SetName }): boolean {
  return def.id !== GLITCH_DEF_ID && almanacSets(false).includes(def.set);
}

/** R9231000: a card's address in the Almanac: its own page's, else `?card=` (R630) on the Almanac. */
export function almanacCardPath(def: { readonly id: string; readonly set: SetName }): string {
  return hasCardPage(def) ? paths.almanacCard(def.id) : `${paths.almanac}?card=${encodeURIComponent(def.id)}`;
}

/** R279, R3887000: every card a card's text names, token or not, the card itself left out, in the text's order. */
export function referencesOf<T extends { readonly id: string; readonly refs?: readonly string[] }>(
  cards: Readonly<Record<string, T>>,
  def: T,
): T[] {
  return [...new Set(def.refs ?? [])].flatMap((id) => {
    const named = cards[id];
    return named !== undefined && id !== def.id ? [named] : [];
  });
}
