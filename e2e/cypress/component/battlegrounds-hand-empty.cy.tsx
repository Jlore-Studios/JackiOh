// R10443000: an empty shop hand keeps its place with one card-sized dashed "Hand empty" outline,
// so selling or playing the last hand card moves no other shop row. At phone width upright the
// outline is visible and the hand row keeps its height as the last card leaves and comes back.
// Run: pnpm --dir e2e test:component --spec cypress/component/battlegrounds-hand-empty.cy.tsx

import BattlegroundsScreen from "../../../apps/web/src/battlegrounds/BattlegroundsScreen.tsx";
import { BattlegroundsContext } from "../../../apps/web/src/battlegrounds/store.ts";
import { card, shopView, testStore, type TestStore } from "../../../apps/web/src/battlegrounds/test/fixtures.ts";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { must, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const WIDTH = 390;
const HEIGHT = 844;
/** Subpixel rounding between two layouts of the same grid. */
const SLACK_PX = 1;

/** The shop rows whose places must not move: the tavern above, the hero beside the hand's row, and the hand itself. */
const ROWS = [".bg-tavern", ".bg-seat", ".bg-hand"] as const;

type RowBoxes = Record<(typeof ROWS)[number], { top: number; height: number }>;

function readRows(doc: Document): RowBoxes {
  return Object.fromEntries(
    ROWS.map((selector) => {
      const box = rectOf(must(doc.querySelector(selector), selector));
      return [selector, { top: box.top, height: box.height }];
    }),
  ) as RowBoxes;
}

function expectSameRows(where: string, before: RowBoxes, after: RowBoxes): void {
  for (const selector of ROWS) {
    expect(Math.abs(after[selector].top - before[selector].top), `${selector} stands still ${where}`).to.be.at.most(SLACK_PX);
    expect(Math.abs(after[selector].height - before[selector].height), `${selector} keeps its height ${where}`).to.be.at.most(SLACK_PX);
  }
}

describe("R10443000 the empty shop hand keeps its row at phone width", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  it("R10443000 the hand row keeps its height at phone width when the last card leaves", () => {
    cy.viewport(WIDTH, HEIGHT);
    const wanted = card("bg-spikey-steven");
    const empty = shopView({ hand: [] });
    const store: TestStore = testStore(empty);
    cy.mount(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );

    // Empty: one visible outline in the hand row, worded as the duel's (R504).
    cy.get(ts(bgTestid.handEmpty)).should("be.visible").and("contain.text", "Hand empty");
    const seen: { empty?: RowBoxes; full?: RowBoxes } = {};
    cy.document({ log: false }).should((doc) => {
      const outline = must(doc.querySelector(ts(bgTestid.handEmpty)), "the outline");
      const box = rectOf(outline);
      expect(box.width * box.height, "the outline is drawn").to.be.greaterThan(0);
      seen.empty = readRows(doc);
    });

    // A card arrives: the outline goes, the card stands in the same row.
    cy.then(() => {
      store.set({ view: shopView({ hand: [wanted] }) });
    });
    cy.get(ts(bgTestid.handEmpty)).should("not.exist");
    cy.get(ts(bgTestid.card(wanted.uid))).should("be.visible");
    cy.document({ log: false }).should((doc) => {
      seen.full = readRows(doc);
      expectSameRows("when the first card arrives", must(seen.empty, "the empty rows"), must(seen.full, "the full rows"));
    });

    // The last card leaves: the outline comes back and no other shop row moves.
    cy.then(() => {
      store.set({ view: empty });
    });
    cy.get(ts(bgTestid.handEmpty)).should("be.visible");
    cy.document({ log: false }).should((doc) => {
      expectSameRows("when the last card leaves", must(seen.full, "the full rows"), readRows(doc));
    });
  });
});
