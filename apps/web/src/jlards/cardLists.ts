// The two lists of the shop's foot: every card you own, and what the enemy bought, grouped and counted.

import type { BoughtCard, JlardsDeckCard, PlayerView } from "@jackioh/shared";

import type { CardListDescriptor, CardListSource } from "../cards/index.ts";
import type { CardLookup } from "../game/catalog.ts";
import { hasFace, namedFace } from "../game/faces.ts";

export type CountedCard = { defId: string; radiant: boolean; count: number };

/** One entry per card and face, in the order they are first met. */
export function countCards(cards: readonly { defId: string; radiant: boolean; count?: number }[]): CountedCard[] {
  const counted = new Map<string, CountedCard>();
  for (const card of cards) {
    const key = keyOf(card);
    const entry = counted.get(key);
    if (entry === undefined) counted.set(key, { defId: card.defId, radiant: card.radiant, count: card.count ?? 1 });
    else entry.count += card.count ?? 1;
  }
  return [...counted.values()];
}

function keyOf(card: { defId: string; radiant: boolean }): string {
  return `${card.defId}:${card.radiant ? "radiant" : "base"}`;
}

/** A deck reads as a shop does: what makes mana, what makes Valor, then the rest, each by cost. */
function rankOf(lookup: CardLookup | null, card: CountedCard): number {
  const tags = lookup?.(card.defId, card.radiant)?.tags ?? [];
  return tags.includes("Currency") ? 0 : tags.includes("Valor") ? 1 : 2;
}

function costOf(lookup: CardLookup | null, card: CountedCard): number {
  const cost = lookup?.(card.defId, card.radiant)?.def?.cost;
  return typeof cost === "number" ? cost : Number.MAX_SAFE_INTEGER;
}

export function deckCards(deck: readonly JlardsDeckCard[], lookup: CardLookup | null): CountedCard[] {
  return countCards(deck).toSorted(
    (a, b) => rankOf(lookup, a) - rankOf(lookup, b) || costOf(lookup, a) - costOf(lookup, b) || keyOf(a).localeCompare(keyOf(b)),
  );
}

/** Newest first. */
export function boughtCards(bought: readonly BoughtCard[]): CountedCard[] {
  return countCards(bought.toReversed());
}

export function totalOf(cards: readonly CountedCard[]): number {
  return cards.reduce((sum, card) => sum + card.count, 0);
}

/** The list as the board's own pile lists take it: a face is built only for a row that is drawn. */
export function sourceOf(cards: readonly CountedCard[], view: PlayerView, lookup: CardLookup | null): CardListSource {
  const listed = cards.filter((card) => hasFace(card.defId));
  const descriptors: CardListDescriptor[] = listed.map((card) => ({ key: keyOf(card), count: card.count }));
  return {
    descriptors,
    faceAt: (at) => {
      const card = listed[at];
      return card === undefined ? null : namedFace(lookup, view, { defId: card.defId, radiant: card.radiant });
    },
    view,
    lookup,
  };
}
