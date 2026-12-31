// #10444: on a phone held upright a table portrait's keyword chips and marks stand beside its face
// (battlegrounds/TableBadges.tsx), and every one of them stays inside its own card: none lies over the card
// beside it, so a "+n" takes no tap of a neighbour or of its own card's middle (R2122000), and
// none over its own tier, stats or name where the card has the room. The shop, the lanes and a
// Unit in the backrow, the viewer's own and a watched player's, on the narrowest phones up. jsdom lays nothing out,
// so it is measured here.
// Run: pnpm --dir e2e test:component --spec cypress/component/battlegrounds-table-badges.cy.tsx (--expose shots=1 for its pictures)

import type { ReactElement } from "react";

import type { BgCardView, BgView } from "@jackioh/run";

import BattlegroundsScreen from "../../../apps/web/src/battlegrounds/BattlegroundsScreen.tsx";
import { WatchedShop } from "../../../apps/web/src/battlegrounds/WatchedShop.tsx";
import { BattlegroundsContext } from "../../../apps/web/src/battlegrounds/store.ts";
import { card, shopView, testStore } from "../../../apps/web/src/battlegrounds/test/fixtures.ts";
import { KEYWORD_CHIPS_MAX } from "../../../apps/web/src/cards/MinionFace.tsx";
import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { expectNoBlockingViolations, expectNoViolationsOf } from "../../support/a11y.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";

const PHONES = [
  [320, 568],
  [360, 640],
  [360, 780],
  [390, 844],
  [430, 932],
] as const;

/** Subpixel rounding. */
const SLACK_PX = 0.5;
/** A card this wide has room for two rows of chips, and so for every chip its face would name. */
const TWO_ROWS_PX = 60;
/** From here a name stands on one line; a narrower card wraps it up over the art (names.css), under the chips. */
const ONE_LINE_NAME_PX = 53;
/** Narrower than this (a backrow Unit on a 320px phone) not one row of chips fits between the tier and the stats. */
const ONE_ROW_PX = 35;

const UNIT = "bg-personal-trainer";
/** Three chips, as bg-krul prints them; two, a "+n" and Durability; a Starship Piece's, which wears its count too. */
const THREE: BgCardView["keywords"] = [{ kind: "Rush" }, { kind: "Windfury" }, { kind: "Frenzy" }];
const FOLDED: BgCardView["keywords"] = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Poisonous" }, { kind: "Windfury" }, { kind: "Durability", n: 2 }];
const PIECE: BgCardView["keywords"] = [{ kind: "Starship Piece" }, { kind: "Ranged" }, { kind: "Windfury" }];
/** The widest chips there are: each with a number. */
const NUMBERED: BgCardView["keywords"] = [{ kind: "Spell Damage", n: 2 }, { kind: "Lucky", n: 3 }, { kind: "Unlucky", n: 2 }];

const units = (...sets: BgCardView["keywords"][]): BgCardView[] => sets.map((keywords) => card(UNIT, { attack: 12, health: 12, keywords }));

function crowded(): BgView {
  const view = shopView();
  const own = {
    ...view.own,
    slots: 5,
    board: units(THREE, FOLDED, PIECE, NUMBERED, THREE),
    backrow: units(FOLDED, THREE, NUMBERED, PIECE, FOLDED),
    shop: { ...view.own.shop, units: units(THREE, FOLDED, PIECE, NUMBERED, FOLDED, THREE) },
  };
  return { ...view, own };
}

const MARKS = ".table-badges :is(.keyword, .cf-kw-more, .board-mark)";
const CARDS = '.bg-tavern .bg-card[data-table="unit"], .bg-lanes .bg-card[data-table="unit"]';
/** Two rows of five, and the shop's six. */
const CARDS_DRAWN = 16;

function expectMarksInside(doc: Document): void {
  const cards = [...doc.querySelectorAll<HTMLElement>(CARDS)];
  expect(cards.length, "every portrait is drawn").to.eq(CARDS_DRAWN);
  for (const [at, portrait] of cards.entries()) {
    const box = rectOf(portrait);
    const name = `card ${String(at)} (${box.width.toFixed(0)}x${box.height.toFixed(0)})`;
    const marks = [...portrait.querySelectorAll<HTMLElement>(MARKS)];
    const named = portrait.querySelectorAll(".table-badges .keyword").length;
    const more = Number(portrait.querySelector(".table-badges .cf-kw-more")?.textContent ?? 0);
    const chips = portrait.querySelector('.table-badges [data-mark="durability"]') === null ? THREE.length : FOLDED.length - 1;
    expect(named + more, `${name} names or counts every chip`).to.eq(chips);
    if (box.width >= TWO_ROWS_PX) expect(named, `${name} names all it has room for`).to.eq(chips === THREE.length ? chips : KEYWORD_CHIPS_MAX - 1);
    const clear = [".cost-gem"];
    if (box.width >= ONE_ROW_PX) clear.push(".stat-attack", ".stat-health");
    if (box.width >= ONE_LINE_NAME_PX) clear.push(".card-name");
    const parts = clear.map((part) => ({ part, edge: rectOf(must(portrait.querySelector(part), part)) }));
    for (const [index, mark] of marks.entries()) {
      const label = `${name}: ${mark.textContent}`;
      const edge = rectOf(mark);
      expect(edge.width * edge.height, `${label} is drawn`).to.be.greaterThan(0);
      expect(edge.left, `${label} starts inside its card`).to.be.at.least(box.left - SLACK_PX);
      expect(edge.right, `${label} ends inside its card`).to.be.at.most(box.right + SLACK_PX);
      expect(edge.top, `${label} is under its card's top`).to.be.at.least(box.top - SLACK_PX);
      expect(edge.bottom, `${label} is over its card's foot`).to.be.at.most(box.bottom + SLACK_PX);
      for (const { part, edge: other } of parts) expect(overlaps(edge, other), `${label} lies over ${part}`).to.eq(false);
      for (const other of marks.slice(index + 1)) expect(overlaps(edge, rectOf(other)), `${label} lies over ${other.textContent}`).to.eq(false);
    }
  }
}

/** R2122000: the middle of a tile is the card's own tap, so no "+n" takes it, whatever the card's size. */
function expectCentersFree(doc: Document): void {
  const covered = [...doc.querySelectorAll<HTMLElement>(CARDS)].flatMap((portrait, at) => {
    const box = rectOf(portrait);
    const hit = doc.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    if (hit !== null && portrait.contains(hit) && hit.closest(".cf-kw-more") === null) return [];
    return [`card ${String(at)} (${box.width.toFixed(0)}x${box.height.toFixed(0)}): ${hit?.className ?? "nothing"} ${hit?.textContent ?? ""}`];
  });
  expect(covered, "portraits whose middle is not the card's own").to.deep.equal([]);
}

function mount(screen: ReactElement): void {
  cy.mount(<BattlegroundsContext.Provider value={testStore(crowded())}>{screen}</BattlegroundsContext.Provider>);
}

describe("#10444 a phone's table portraits keep their marks inside their own card", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  for (const [width, height] of PHONES) {
    for (const [name, screen] of [
      ["shop", <BattlegroundsScreen key="shop" />],
      ["watched", <WatchedShop key="watched" />],
    ] as const) {
      it(`${name} at ${String(width)}x${String(height)}`, () => {
        cy.viewport(width, height);
        mount(screen);
        cy.document().should(expectMarksInside);
        cy.document().should(expectCentersFree);
        // The "+n" is a control inside a card: neither the card nor its name hides it from a screen reader. In the
        // viewer's own shop it lies over the card's press, chip-sized as on a face (R2122000 exempts a card), so
        // axe's target size is not asked there.
        if (name === "watched") expectNoBlockingViolations(`battlegrounds ${name}`);
        else expectNoViolationsOf(`battlegrounds ${name}`, ["nested-interactive", "aria-hidden-focus", "label-content-name-mismatch"]);
        evidenceShot(`battlegrounds-table-badges-${name}-${String(width)}x${String(height)}`, { capture: "viewport", overwrite: true });
      });
    }
  }
});
