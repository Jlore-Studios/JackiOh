// The fixture pre-flight's half of the deck gate (#6900): the same refusals
// `e2e/support/deckable.ts`'s `isDeckableDef` applies (SPEC §2.6 L3: no Token card, no card only a
// rule makes — R674/R1857001, refused wherever a deck is checked by R5497000), as a side-effect-free
// predicate so both `check-fixtures.mjs` and the web's `check-fixtures.test.ts` import it instead of
// restating it. The pre-flight is plain Node and cannot import the TypeScript, so this module — not
// that predicate — is what it shares; the test holds the two outcome-identical on every catalog
// entry, so the next deck-rule change cannot update one copy and silently leave the other behind.

/**
 * Whether a catalog row may sit in a deck: not a Token (`token` or the tag) and made by no rule
 * (`ruleMadeIds`, the generated RULE_MADE_DEF_IDS). Mirrors `isDeckableDef`'s `DeckableRow` shape
 * (`{ id, token, tags }`) so the test feeds identical rows to both.
 */
export function isFixtureDeckableDef(row, ruleMadeIds) {
  if (row.token === true) return false;
  if ((row.tags ?? []).includes("Token")) return false;
  return !ruleMadeIds.includes(row.id);
}
