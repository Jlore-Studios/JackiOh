// The one deck gate the three deck checks share (SPEC §2.6 L3, §9.4 deckbuilding): a catalog entry
// is deckable when it is not a Token (`token` or the tag) and no rule makes it instead of a deck
// (RULE_MADE_DEF_IDS: R674's Glitch, R1857001's Dormant Starship; both refused by R5497000 wherever
// a deck is checked). `commands.ts`'s `deckableIds` (read by `asDeck` and `seedGame`) and
// `playthrough.ts`'s `deckableOf` both apply it; `scripts/check-fixtures.mjs` applies the same gate
// through `scripts/fixture-deckable.mjs` (plain Node, so it cannot import this), and
// `apps/web/src/net/check-fixtures.test.ts` holds the two outcome-identical on every catalog entry
// (#6900).

import { RULE_MADE_DEF_IDS } from "../../apps/web/src/wire/engineConfig.ts";

/** The fields of a catalog entry (`crates/cards/catalog.json`) the deck gates read. */
export type DeckableRow = {
  id: string;
  token?: boolean;
  tags: string[];
};

export function isDeckableDef(def: DeckableRow): boolean {
  if (def.token === true) return false;
  if (def.tags.includes("Token")) return false;
  return !RULE_MADE_DEF_IDS.includes(def.id);
}
