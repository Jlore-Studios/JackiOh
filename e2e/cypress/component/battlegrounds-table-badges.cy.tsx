// #10444: on a phone held upright the marks of a Battlegrounds portrait stand off its face, in the corner of its own
// cell. Portraits run from 28x32 px to about 98x114 there, so at five phone sizes, in the viewer's own shop and in a
// watched one, the real boxes are measured: every mark inside its card's cell, over no other mark, and over nothing the
// card says, every chip named or counted, and the middle of the card still the card's own press. jsdom lays nothing out.
// Run: pnpm --dir e2e test:component --spec cypress/component/battlegrounds-table-badges.cy.tsx (--expose shots=1 for its pictures)

import type { BgCardView, BgView } from "@jackioh/run";

import BattlegroundsScreen from "../../../apps/web/src/battlegrounds/BattlegroundsScreen.tsx";
import { WatchedShop } from "../../../apps/web/src/battlegrounds/WatchedShop.tsx";
import { bgFace } from "../../../apps/web/src/battlegrounds/face.ts";
import { BattlegroundsContext } from "../../../apps/web/src/battlegrounds/store.ts";
import { card, shopView, testStore, type TestStore } from "../../../apps/web/src/battlegrounds/test/fixtures.ts";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { keywordChips } from "../../../apps/web/src/cards/MinionFace.tsx";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { boxes, must, overlaps, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const PHONES = [
  [320, 568],
  [360, 640],
  [390, 664],
  [390, 844],
  [430, 932],
] as const;

/** Subpixel rounding. */
const SLACK_PX = 0.5;
/** Shorter than this (a Unit in the backrow at 320x568, 28x32) and between the tier and the name there are 8 px, under the least chip's 11. */
const NAME_CLEAR_FROM_PX = 40;
/** A name on more lines than one grows up over the art, on every layout (names.css): no mark can keep off it. */
const ONE_LINE = 1.7;

type Keywords = BgCardView["keywords"];
const THREE: Keywords = [{ kind: "First Strike" }, { kind: "Cleave" }, { kind: "Windfury" }];
const FOLDED: Keywords = [...THREE, { kind: "Poisonous" }, { kind: "Lifesteal" }];
const NUMBERED: Keywords = [{ kind: "Lucky", n: 12 }, { kind: "Brittle", n: 10 }, { kind: "Rush" }];

const unit = (id: string, keywords: Keywords, changes: Partial<BgCardView> = {}): BgCardView => card(id, { keywords, attack: 12, health: 13, ...changes });
const row = (): BgCardView[] => [unit("bg-genn", THREE), unit("bg-tubbs", FOLDED), unit("bg-runt", NUMBERED), unit("bg-shield-booster", []), unit("bg-shield-booster", FOLDED)];

/** A full table of Units with marks, and one without. */
function tableView(): BgView {
  const { own } = shopView();
  return shopView({
    shop: { ...own.shop, units: [...row(), unit("bg-runt", [])], spell: card("bg-fortify"), backrow: card("bg-mana-well") },
    board: row(),
    backrow: row(),
    slots: 5,
    hand: [],
  });
}

const cardsOf = ({ own }: BgView): BgCardView[] => [...own.shop.units, ...own.board, ...own.backrow].filter((each) => each !== null);

/** How many chips a Unit's face would name or count. */
function chipsOf(each: BgCardView): number {
  const { shown, folded } = keywordChips(must(bgFace(each), "face").keywords, 0);
  return shown.length + folded.length;
}

function mount(view: BgView, watched: boolean): TestStore {
  const store = testStore(view);
  cy.mount(<BattlegroundsContext.Provider value={store}>{watched ? <WatchedShop /> : <BattlegroundsScreen />}</BattlegroundsContext.Provider>);
  return store;
}

/** What a card says beside its marks: its tier and stats, its tags, and a name of one line. */
function saidBy(root: HTMLElement): [string, DOMRect][] {
  const said = [".cost-gem", ".stat-attack", ".stat-health", ".bg-price", ".bg-pieces", ".bg-kept"].flatMap((selector) => boxes(root, selector).map((box): [string, DOMRect] => [selector, box]));
  const name = must(root.querySelector<HTMLElement>(".card-name"), "the name");
  const { height } = rectOf(name);
  const oneLine = height < parseFloat(getComputedStyle(name).lineHeight) * ONE_LINE;
  return oneLine && rectOf(root).height >= NAME_CLEAR_FROM_PX ? [...said, ["the name", rectOf(name)]] : said;
}

function expectMarksClear(doc: Document, view: BgView): void {
  for (const each of cardsOf(view)) {
    const root = must(doc.querySelector<HTMLElement>(ts(bgTestid.card(each.uid))), "the card");
    const cell = rectOf(must(root.closest(".bg-cell, .zone"), "the card's cell"));
    const { width, height } = rectOf(root);
    const which = `${String(each.id)} ${String(Math.round(width))}x${String(Math.round(height))} in ${root.closest(".bg-tavern") === null ? "a lane" : "the tavern"}`;
    expect(boxes(root, ".cf :is(.keyword, .cf-kw-more)").length, `${which}: marks on the face`).to.eq(0);

    const marks = boxes(root, ".table-badges :is(.keyword, .cf-kw-more)");
    const counted = Number(root.querySelector(".table-badges .cf-kw-more")?.textContent.slice(1) ?? 0);
    const named = marks.length - (counted > 0 ? 1 : 0);
    expect(named + counted, `${which}: chips named and counted`).to.eq(chipsOf(each));
    marks.forEach((mark, at) => {
      expect(mark.left, `${which}: mark ${String(at)} starts in its cell`).to.be.at.least(cell.left - SLACK_PX);
      expect(mark.right, `${which}: mark ${String(at)} ends in its cell`).to.be.at.most(cell.right + SLACK_PX);
      expect(Math.min(mark.top - cell.top, cell.bottom - mark.bottom), `${which}: mark ${String(at)} stands in its cell`).to.be.at.least(-SLACK_PX);
      expect(marks.slice(at + 1).some((other) => overlaps(mark, other)), `${which}: mark ${String(at)} is over another`).to.eq(false);
      for (const [what, box] of saidBy(root)) expect(overlaps(mark, box), `${which}: mark ${String(at)} is over ${what}`).to.eq(false);
    });

    const kept = root.querySelector(".bg-kept");
    if (kept !== null) expect(kept.scrollWidth, `${which}: "Kept" is whole`).to.be.at.most(kept.clientWidth);
    // R2122000: a press on the middle of a card is the card's.
    const middle = doc.elementFromPoint(rectOf(root).left + width / 2, rectOf(root).top + height / 2);
    expect(root.contains(middle), `${which}: its middle is its own`).to.eq(true);
    expect(middle?.closest(".table-badges") ?? null, `${which}: its middle is no mark`).to.eq(null);
  }
}

describe("#10444 a Battlegrounds portrait's marks on a phone held upright", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  for (const [width, height] of PHONES) {
    for (const watched of [false, true]) {
      const where = `${watched ? "watched" : "own"} shop at ${String(width)}x${String(height)}`;
      it(`#10444 every mark keeps to its cell and off what the card says: ${where}`, () => {
        cy.viewport(width, height);
        const plain = tableView();
        const store = mount(plain, watched);
        cy.get(".table-badges").should("have.length", cardsOf(plain).filter((each) => chipsOf(each) > 0).length);
        cy.document().should((doc) => {
          expectMarksClear(doc, plain);
        });
        // The tags come, "Kept" and the piece count's second line: the marks stand anew, clear of them.
        const units = plain.own.shop.units.map((each) => ({ ...each, kept: true }));
        const tagged: BgView = { ...plain, own: { ...plain.own, starship: { attack: 2, health: 2 }, shop: { ...plain.own.shop, units } } };
        cy.then(() => {
          store.set({ view: tagged });
        });
        if (!watched) cy.get(".bg-kept").should("have.length", units.length);
        cy.document().should((doc) => {
          expectMarksClear(doc, tagged);
        });
        evidenceShot(`battlegrounds-table-badges-${watched ? "watched" : "own"}-${String(width)}x${String(height)}`, { capture: "viewport", overwrite: true });
      });
    }
  }

  it("#10444 a phone turned on its side has its chips on the face again, and back", () => {
    const view = tableView();
    cy.viewport(390, 844);
    mount(view, false);
    cy.get(".table-badges").should("exist");
    cy.viewport(844, 390);
    cy.get(".table-badges").should("not.exist");
    cy.get(".bg-lanes .cf .keyword:visible").should("exist");
    cy.viewport(390, 844);
    cy.document().should((doc) => {
      expectMarksClear(doc, view);
    });
  });
});
