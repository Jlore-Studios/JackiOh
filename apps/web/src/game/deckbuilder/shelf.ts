// R630's shelf, the cards the Card Almanac shows, kept apart from `filters.ts` (which imports the
// client's aliases) so the build's static `/almanac` page (`apps/web/static-pages.ts`) lists exactly
// the cards the page does, from one rule.

import { paths } from "../../net/navigate.ts";
import { SHIPPED_SETS, type SetName } from "../../wire/catalog.ts";
import { GLITCH_DEF_ID } from "../../wire/engineConfig.ts";

/** R10561001: the Almanac's tabs that hold catalog cards. */
export type CardTab = "cards" | "jlards" | "infinite-assault";

/** §8.13: the single-player set with a tab of its own (R5131000). */
export const ASSAULT_SET: SetName = "Infinite Assault";

/** §8.20: Jlore Jlards' own cards, which no deck holds. */
export const JLARDS_SET: SetName = "Jlore Jlards";

/**
 * R10561001: the sets of each tab, in its order. The card game's are the ones that ship (R1380, R1420), as the deck
 * builder's are. Boss and Boss-X have no tab (R5131000).
 */
const TAB_SETS: Readonly<Record<CardTab, readonly SetName[]>> = {
  cards: SHIPPED_SETS,
  jlards: [JLARDS_SET],
  "infinite-assault": [ASSAULT_SET],
};

export function almanacSets(tab: CardTab): readonly SetName[] {
  return TAB_SETS[tab];
}

/** Every set the Almanac shows on some tab, the ones that ship first. */
export const ALMANAC_SETS: readonly SetName[] = [...TAB_SETS.cards, ...TAB_SETS["infinite-assault"], ...TAB_SETS.jlards];

/** The tab a set's cards are on; null for a set on none. */
export function almanacTabOf(set: SetName): CardTab | null {
  return (Object.keys(TAB_SETS) as CardTab[]).find((tab) => TAB_SETS[tab].includes(set)) ?? null;
}

/** Every catalog id of a tab's sets but Glitch's (R674), in catalog order. */
export function almanacShelf(cards: Readonly<Record<string, { readonly set: SetName }>>, tab: CardTab): string[] {
  const sets = almanacSets(tab);
  return Object.keys(cards).filter((id) => {
    const def = cards[id];
    return def !== undefined && id !== GLITCH_DEF_ID && sets.includes(def.set);
  });
}

/** R9231000: whether a card has a page of its own at `/almanac/<id>`: the cards `almanacShelf(cards, "cards")` lists. */
export function hasCardPage(def: { readonly id: string; readonly set: SetName }): boolean {
  return def.id !== GLITCH_DEF_ID && almanacTabOf(def.set) === "cards";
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
