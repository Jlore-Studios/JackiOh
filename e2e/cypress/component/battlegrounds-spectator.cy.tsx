// #9939 (R9939000): watching a living player once out of a Battlegrounds game. The real screen over a lobby that bots
// played on the real engine, on a shop and in a fight, at every menu size and on a phone held on its side: the pop-up
// with the player's name, both switches, Play again and Leave, and the watched board, are all inside the window with
// neither over the other, and every control takes a finger. jsdom lays nothing out, so it is measured here.
// Run: pnpm --dir e2e test:component --spec cypress/component/battlegrounds-spectator.cy.tsx (--expose shots=1 for its pictures)

import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import BattlegroundsScreen from "../../../apps/web/src/battlegrounds/BattlegroundsScreen.tsx";
import { Spectator } from "../../../apps/web/src/battlegrounds/Spectator.tsx";
import { BattlegroundsContext, type BgWatched } from "../../../apps/web/src/battlegrounds/store.ts";
import { fightWhere, shopView, spectating, testStore } from "../../../apps/web/src/battlegrounds/test/fixtures.ts";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { MENU_SIZES } from "../../support/config.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { HIT_MIN_PX } from "../../support/hitAreas.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

/** Phones on their side, as spec 66's, and upright the narrowest one, a short one, and each side of the height where spectator.css makes room. */
const PHONES = [
  { label: "phone-sideways-844x390", width: 844, height: 390 },
  { label: "phone-sideways-667x375", width: 667, height: 375 },
  { label: "phone-320x568", width: 320, height: 568 },
  { label: "phone-375x667", width: 375, height: 667 },
  { label: "phone-390x780", width: 390, height: 780 },
  { label: "phone-390x782", width: 390, height: 782 },
];

/** Subpixel rounding. */
const SLACK_PX = 1;
/** Less than this and nobody can tell what a card is. */
const CARD_LEAST_PX = 30;
/** Two of the row's gaps and the gap span's own width, rounded up: more and the ware has left its Units. */
const GAP_MOST_PX = 40;
const LONG_NAME = "Bartholomew_Featherston";

/** The controls of the pop-up. */
const CONTROLS = [bgTestid.watchPrevious, bgTestid.watchNext, bgTestid.again, bgTestid.leave];

type Stage = { name: "shop" | "fight" | "friends-shop"; watched: () => BgWatched; board: string; cards: string; seatless?: boolean };

function named({ view, fight }: BgWatched): BgWatched {
  return { view: { ...view, seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, name: LONG_NAME } : seat)) }, fight };
}

const late = (): BgWatched => fightWhere((fight) => fight.round > 5 && fight.input.p1.units.length > 3 && fight.input.p2.units.length > 3);

const SHOP = {
  watched: (): BgWatched => {
    const { view } = late();
    const first = shopView().own;
    const own = { ...first, board: view.own.board, backrow: view.own.backrow, hand: first.shop.units };
    return named({ view: { ...view, phase: "shop", own }, fight: null });
  },
  board: ts(bgTestid.watchedShop),
  cards: `${ts(bgTestid.watchedShop)} .bg-row[data-area="units"] .bg-card, ${ts(bgTestid.tavern)} .bg-card`,
};

const STAGES: readonly Stage[] = [
  { name: "shop", ...SHOP },
  // R9939001: a friend's game, in which the viewer has no place and nothing to play again.
  { name: "friends-shop", ...SHOP, seatless: true },
  { name: "fight", watched: () => named(late()), board: ".bg-battle .field", cards: ".bg-battle .zone .card" },
];

function mount(stage: Stage): void {
  const watched = stage.watched();
  const viewer = watched.view.seats.findIndex((_, seat) => seat !== watched.view.seat && seat !== watched.fight?.foe.seat);
  const table = spectating(watched, viewer);
  const store = testStore(table.view);
  // An hour, so the fight stays on its first boards while it is measured.
  store.set({ ...table, deadline: performance.now() + 3_600_000 });
  cy.mount(
    <BattlegroundsContext.Provider value={store}>
      {stage.seatless === true ? <Spectator seatless onLeave={() => undefined} result={<p>5 s behind</p>} /> : <BattlegroundsScreen onAgain={() => undefined} onLeave={() => undefined} result={<p>Your rating changes once the game is over.</p>} />}
    </BattlegroundsContext.Provider>,
  );
}

function expectInside(win: Window, name: string, element: Element): void {
  const box = rectOf(element);
  expect(box.width * box.height, `${name} is drawn`).to.be.greaterThan(0);
  expect(Math.min(box.left, box.top), `${name} starts inside the window`).to.be.at.least(-SLACK_PX);
  expect(box.right, `${name} ends inside the window`).to.be.at.most(win.innerWidth + SLACK_PX);
  expect(box.bottom, `${name} ends inside the window`).to.be.at.most(win.innerHeight + SLACK_PX);
}

describe("R9939000 the spectator's screen", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  for (const stage of STAGES) {
    it(`shows the ${stage.name}, the player's name and every control at once at each size`, () => {
      for (const size of [...MENU_SIZES, ...PHONES]) {
        cy.viewport(size.width, size.height);
        mount(stage);
        cy.get(ts(bgTestid.watchName)).should("contain.text", LONG_NAME);
        cy.get(stage.cards).should("have.length.greaterThan", 3);
        cy.window().should((win) => {
          const { document: doc } = win;
          expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([size.width, size.height]);
          expect(doc.documentElement.scrollHeight, "the page's height").to.be.at.most(win.innerHeight + SLACK_PX);
          expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(win.innerWidth + SLACK_PX);
          const panel = must(doc.querySelector(ts(bgTestid.watchPanel)), "the pop-up");
          const board = must(doc.querySelector(stage.board), "the board");
          expectInside(win, "the pop-up", panel);
          expectInside(win, "the board", board);
          expect(overlaps(rectOf(panel), rectOf(board)), "the pop-up is over the board").to.eq(false);
          expectInside(win, "the name", must(doc.querySelector(ts(bgTestid.watchName)), "the name"));
          for (const id of CONTROLS.filter((id) => stage.seatless !== true || id !== bgTestid.again)) {
            const control = must(doc.querySelector(ts(id)), id);
            const box = rectOf(control);
            expectInside(win, id, control);
            expect(Math.min(box.width, box.height), `${id} takes a finger`).to.be.at.least(HIT_MIN_PX - SLACK_PX);
            const hit = doc.elementFromPoint((box.left + box.right) / 2, (box.top + box.bottom) / 2);
            expect(control.contains(hit), `a tap on ${id} reaches it`).to.eq(true);
          }
          // The stage may scroll to the fight's own buttons, never cut them off.
          const cell = must(doc.querySelector(".bg-spectator__stage"), "the stage");
          const foot = rectOf(cell).top + cell.scrollHeight;
          if (cell.scrollHeight > cell.clientHeight + SLACK_PX) {
            expect(win.getComputedStyle(cell).overflowY, "a stage taller than its cell scrolls").to.eq("auto");
          }
          for (const button of cell.querySelectorAll("button")) {
            expect(rectOf(button).bottom, "the stage reaches its last button").to.be.at.most(foot + SLACK_PX);
          }
          const cards = [...doc.querySelectorAll(stage.cards)];
          for (const [at, card] of cards.entries()) {
            expectInside(win, "a card", card);
            expect(rectOf(card).width, "a card's width").to.be.at.least(CARD_LEAST_PX);
            const under = cards.slice(at + 1).filter((other) => overlaps(rectOf(card), rectOf(other)));
            expect(under.length, "the cards one lies over").to.eq(0);
          }
          for (const button of cell.querySelectorAll(".control-bar button")) {
            expect(cards.filter((card) => overlaps(rectOf(card), rectOf(button))).length, "the cards a button lies over").to.eq(0);
          }
        });
        evidenceShot(`battlegrounds-spectator-${stage.name}-${size.label}`, { capture: "viewport", overwrite: true });
      }
    });
  }

  it("keeps a phone's watched tavern together in the middle of one row", () => {
    cy.viewport(390, 780);
    for (const count of [1, 3]) {
      const watched = SHOP.watched();
      const { own } = watched.view;
      const shop = { ...own.shop, units: own.shop.units.slice(0, count), backrow: null };
      mount({ name: "shop", ...SHOP, watched: () => ({ ...watched, view: { ...watched.view, own: { ...own, shop } } }) });
      cy.get(`${ts(bgTestid.tavern)} > .bg-cell`).should("have.length", count + 1);
      cy.get(ts(bgTestid.tavern)).should(([tavern]) => {
        const row = rectOf(must(tavern, "the tavern"));
        const cells = [...must(tavern, "the tavern").querySelectorAll(":scope > .bg-cell")].map(rectOf);
        const first = must(cells[0], "the first Unit");
        const ware = must(cells.at(-1), "the ware");
        const last = must(cells.at(-2), "the last Unit");
        expect(ware.top, "the ware stands beside the Units").to.be.lessThan(last.bottom);
        expect(ware.left - last.right, "the gap before the ware").to.be.within(0, GAP_MOST_PX);
        expect(Math.abs(first.left - row.left - (row.right - ware.right)), "off the middle").to.be.at.most(2 * SLACK_PX);
      });
    }
  });
});
