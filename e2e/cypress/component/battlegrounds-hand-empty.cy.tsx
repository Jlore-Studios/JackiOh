// R10443000: an empty shop hand keeps its place with one card-sized dashed "Hand empty" outline,
// so selling or playing the last hand card moves no other shop row. On a phone, upright and on its
// side, and on a desktop the outline measures what a hand card does, and the tavern, the hero and the hand keep
// their boxes as the last card leaves and comes back.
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

/** Subpixel rounding between two layouts of the same grid. */
const SLACK_PX = 1;

/** The shop parts whose boxes must not move: the tavern, the hero, and the hand itself. */
const PARTS = [".bg-tavern", ".bg-seat", ".bg-hand"] as const;
const EDGES = ["left", "top", "width", "height"] as const;

type Box = Record<(typeof EDGES)[number], number>;
/** The parts' boxes, and that of the one thing in the hand: the outline, or the card's place. */
type Layout = { parts: Record<(typeof PARTS)[number], Box>; held: Box };

function readLayout(doc: Document, held: string): Layout {
  const read = (selector: string): Box => {
    const { left, top, width, height } = rectOf(must(doc.querySelector(selector), selector));
    return { left, top, width, height };
  };
  return {
    parts: Object.fromEntries(PARTS.map((selector) => [selector, read(selector)])) as Layout["parts"],
    held: read(held),
  };
}

function expectSameBox(what: string, before: Box, after: Box): void {
  for (const edge of EDGES) expect(after[edge], `${what}: ${edge}`).to.be.closeTo(before[edge], SLACK_PX);
}

function expectSameLayout(when: string, before: Layout, after: Layout): void {
  for (const selector of PARTS) expectSameBox(`${selector} stands still ${when}`, before.parts[selector], after.parts[selector]);
  expectSameBox(`the outline is a card's size and in its place ${when}`, before.held, after.held);
}

const OUTLINE = ts(bgTestid.handEmpty);
const CARD_PLACE = ".bg-hand > li:not(.bg-heard, .bg-hand-empty)";

const HERO = "bg-hero-gary";
/** Marks beside the hero's power, which leave the hand the least width on a phone on its side. */
const AUGMENTS = ["bg-aug-midlane-menace", "bg-aug-extra-shelf", "bg-aug-rainy-day-jar"];

/** The viewer's shop as a real game draws it: a hero, so its power is drawn, and `augments` beside it. */
function seatedShop(hand: ReturnType<typeof card>[], augments: string[]): ReturnType<typeof shopView> {
  const view = shopView({ hand, augments });
  return { ...view, seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, hero: HERO } : seat)) };
}

/** Empty, then one card, then empty again: one layout throughout. */
function expectHandKeepsItsPlace(width: number, height: number, augments: string[] = []): void {
  cy.viewport(width, height);
  const wanted = card("bg-spikey-steven");
  const empty = seatedShop([], augments);
  const store: TestStore = testStore(empty);
  cy.mount(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );

  cy.get(ts(bgTestid.power)).should("be.visible");
  cy.get(".bg-marks > li").should("have.length", augments.length);

  // Empty: one visible outline in the hand row, worded as the duel's (R504).
  cy.get(OUTLINE).should("be.visible").and("contain.text", "Hand empty");
  const seen: { empty?: Layout; full?: Layout } = {};
  cy.document({ log: false }).should((doc) => {
    seen.empty = readLayout(doc, OUTLINE);
    expect(seen.empty.held.width, "the outline has a width").to.be.greaterThan(0);
  });

  // A card arrives: the outline goes, and the card stands where it was.
  cy.then(() => {
    store.set({ view: seatedShop([wanted], augments) });
  });
  cy.get(OUTLINE).should("not.exist");
  cy.get(ts(bgTestid.card(wanted.uid))).should("be.visible");
  cy.document({ log: false }).should((doc) => {
    seen.full = readLayout(doc, CARD_PLACE);
    expectSameLayout("when the first card arrives", must(seen.empty, "the empty layout"), seen.full);
  });

  // The last card leaves: the outline comes back, and nothing moves.
  cy.then(() => {
    store.set({ view: empty });
  });
  cy.get(OUTLINE).should("be.visible");
  cy.document({ log: false }).should((doc) => {
    expectSameLayout("when the last card leaves", must(seen.full, "the full layout"), readLayout(doc, OUTLINE));
  });
}

describe("R10443000 the empty shop hand keeps its place", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  it("R10443000 the hand row keeps its height at phone width when the last card leaves", () => {
    expectHandKeepsItsPlace(390, 844);
  });

  it("R10443000 beside the hero on a desktop the outline is as wide as a card, and the hero stands still", () => {
    expectHandKeepsItsPlace(1920, 1080);
  });

  // The shop's columns share the width here, and each mark takes from the hand's.
  for (const [width, height] of [
    [568, 320],
    [667, 375],
  ] as const) {
    for (const held of [0, 1, AUGMENTS.length]) {
      it(`R10443000 on a phone on its side (${String(width)}x${String(height)}) with ${String(held)} augments the hero and the hand stand still`, () => {
        expectHandKeepsItsPlace(width, height, AUGMENTS.slice(0, held));
      });
    }
  }
});
