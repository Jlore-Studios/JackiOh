// The three deck gates agree: `seedGame`/`asDeck` (`support/commands.ts`), `deckableOf`
// (`support/playthrough.ts`) and `scripts/check-fixtures.mjs` all refuse the two rule-made ids
// through one predicate, `isDeckableDef` (`support/deckable.ts`). Pins both rule-made ids out and
// an ordinary id in; no ruling id, since the rule already exists (SPEC §2.6 L3, §9.4, R674, R1857001).
// Run with:
//   pnpm --dir e2e test:component --spec cypress/component/deckable.cy.tsx

import { isDeckableDef, type DeckableRow } from "../../support/deckable.ts";

/** Minimal rows mirroring `crates/cards/catalog.json`: the Glitch (token, Token-tagged, rule-made). */
const GLITCH: DeckableRow = { id: "classic-t-glitch", token: true, tags: ["Token"] };
/** The Dormant Starship: `token:false` and no Token tag, refused only as rule-made (R1857001). */
const STARSHIP: DeckableRow = { id: "stinkyscape-t-dormant-starship", token: false, tags: ["Starship"] };
/** An ordinary deckable id: Core Unit, `token:false`, no Token tag, made by no rule. */
const CORE_UNIT: DeckableRow = { id: "core-002", token: false, tags: ["Human"] };

describe("deckable", () => {
  it("excludes the two rule-made ids", () => {
    expect(isDeckableDef(GLITCH)).to.eq(false);
    expect(isDeckableDef(STARSHIP)).to.eq(false);
    const ids = new Set([GLITCH, STARSHIP, CORE_UNIT].filter(isDeckableDef).map((def) => def.id));
    expect(ids.has("classic-t-glitch")).to.eq(false);
    expect(ids.has("stinkyscape-t-dormant-starship")).to.eq(false);
  });

  it("keeps an ordinary deckable id", () => {
    expect(isDeckableDef(CORE_UNIT)).to.eq(true);
  });
});
