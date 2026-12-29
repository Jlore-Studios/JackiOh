// A card's definition by id, for the tests that read the catalog.

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";

export function def(id: string): CardDef {
  const found = CATALOG[id];
  if (found === undefined) throw new Error(`the catalog has no ${id}`);
  return found;
}

/** A token's definition as one with no printed rarity would read: R9997000 gave every shipped token one, so a test of Token's own look builds its own. */
export function unrated(id: string): ReturnType<typeof def> {
  const card = { ...def(id) };
  delete card.printedRarity;
  return card;
}
