// The practice sandbox's card search and the cards its tools can name (#923, R923000–R923003). Nothing here is a
// rule (rule 7): the engine decides, and a card it would refuse (an unshipped set's, R1420) is never offered.

import { setShips, type ActionBody, type CardDef, type CardDefs, type PlayerView, type SandboxOp } from "@jackioh/shared";

import { CARD_TABLES, readerTerms } from "../cards/chinese.ts";
import { readerWords } from "../game/deckbuilder/filters.ts";
import { getLocale, type Locale } from "../i18n/i18n.ts";
import { foldForSearch } from "../i18n/searchFold.ts";
import { SANDBOX_RESULTS_MAX } from "./config.ts";

/** R923001: every card and token of a set that ships, in catalog order. */
export function spawnableDefs(defs: CardDefs): CardDef[] {
  return Object.values(defs).filter((def) => setShips(def.set));
}

/** Its cost, or an embiggened card's base price. */
function costOf(def: CardDef): number | null {
  if (typeof def.cost === "number") return def.cost;
  if (typeof def.cost === "object") return def.cost.base;
  return null;
}

/** `translated`: whether the reader's language has a card table, whose words join the English ones (R711000). */
function haystack(def: CardDef, translated: boolean): string {
  return foldForSearch(
    [
      def.name,
      def.base.text,
      def.radiant.text,
      def.id,
      def.set,
      def.type,
      def.rarity,
      def.printedRarity ?? "",
      def.token ? "token" : "",
      def.cost === "X" ? "x" : "",
      ...(translated ? readerWords(def, readerTerms()) : []),
    ].join(" "),
  );
}

/** R923001: at most `limit`, in catalog order; every word must match, a number the cost, else part of the `haystack`,
 *  read in `locale` as well as in English. */
export function searchCards(
  defs: readonly CardDef[],
  query: string,
  limit: number = SANDBOX_RESULTS_MAX,
  locale: Locale = getLocale(),
): CardDef[] {
  const translated = CARD_TABLES[locale] !== undefined;
  const words = foldForSearch(query).split(/\s+/u).filter((word) => word.length > 0);
  const found: CardDef[] = [];
  for (const def of defs) {
    if (found.length >= limit) break;
    const text = haystack(def, translated);
    const matches = words.every((word) => (/^\d+$/u.test(word) ? costOf(def) === Number(word) : text.includes(word)));
    if (matches) found.push(def);
  }
  return found;
}

/** The hold reason for "Hold the AI's turn". */
export const SANDBOX_HOLD = "sandbox";

/** The engine's `sandbox`, which the worker logs like any other. */
export function sandboxAction(op: SandboxOp): ActionBody {
  return { type: "sandbox", op };
}

/** One the human can see. */
export type VisibleCard = {
  instanceId: string;
  defId: string;
  /** From the human's view. */
  side: "you" | "opponent";
  where: "field" | "hand" | "graveyard";
};

/** R923003: face-up field cards, the human's hand and both graveyards; face-down enemies and the AI's hand are hidden (R97). */
export function visibleCards(view: PlayerView): VisibleCard[] {
  const cards: VisibleCard[] = [];
  for (const [side, seat] of [
    ["you", view.you],
    ["opponent", view.opponent],
  ] as const) {
    for (const unit of seat.units) {
      if (unit !== null) cards.push({ instanceId: unit.instanceId, defId: unit.defId, side, where: "field" });
    }
    for (const slot of seat.backrow) {
      if (slot !== null && "defId" in slot) cards.push({ instanceId: slot.instanceId, defId: slot.defId, side, where: "field" });
    }
    if (Array.isArray(seat.hand)) {
      for (const card of seat.hand) cards.push({ instanceId: card.instanceId, defId: card.defId, side, where: "hand" });
    }
    for (const card of seat.graveyard) cards.push({ instanceId: card.instanceId, defId: card.defId, side, where: "graveyard" });
  }
  return cards;
}
