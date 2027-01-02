// R9974000: a Battlegrounds puzzle's table, at each size the mode is laid out for: nothing leaves the window, no part
// lies over another, and a card of the enemy's or of the next Refresh can be read. The pull request's pictures come
// from here (`--expose shots=1`).
// Run: pnpm --dir e2e test:component --spec cypress/component/battlegrounds-puzzle.cy.tsx

import type { BgPuzzle } from "../../../apps/web/src/wire/run.ts";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import BgPuzzleBoard from "../../../apps/web/src/puzzles/BgPuzzleBoard.tsx";
import { puzzlesTestid } from "../../../apps/web/src/puzzles/testids.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { battlegrounds, loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const ids = (...names: string[]): { id: string }[] => names.map((id) => ({ id }));
const EMPTY = [null, null, null, null, null];

/** A full table: every row has something in it, so each is as tight as it gets. */
function crowded(): BgPuzzle {
  const answer = battlegrounds("puzzleVersion");
  if (answer.answer !== "puzzleVersion") throw new Error("no version");
  const side = { tier: 4, health: 17, hero: "bg-hero-the-felinors" };
  const shop = { units: ids("bg-direwolf", "bg-corpse-eater", "bg-anime-armor", "bg-cosplayer", "bg-a-wee-whelp"), spell: "bg-fortify", backrow: "bg-explosive-trap" };
  return {
    version: answer.version,
    position: {
      round: 9,
      gold: 10,
      solver: {
        ...side,
        augments: ["bg-aug-extra-shelf", "bg-aug-bench-press"],
        board: [...ids("bg-boulder-fist-ogre", "bg-arg-arg-defender", "bg-4-mana-7-7"), null, null],
        backrow: [{ id: "bg-motion-sensor" }, null, null, null, null],
      },
      enemy: {
        ...side,
        augments: ["bg-aug-extra-shelf", "bg-aug-bench-press"],
        board: ids("bg-direwolf", "bg-gargantuar", "bg-anime-armor", "bg-bad-luck-felinor", "bg-cosplayer"),
        backrow: [{ id: "bg-mana-well" }, ...EMPTY.slice(1)],
      },
      hand: ids("bg-chosen-by-the-sun", "bg-fortify"),
      shop,
      refreshes: [shop, { units: ids("bg-direwolf") }],
    },
    goal: { kind: "winWith", units: 2 },
    seeds: Array.from({ length: 100 }, (_, index) => `seed-${String(index)}`),
  };
}

const PARTS: Record<string, string> = {
  goal: ts(puzzlesTestid.goal),
  enemy: ts(bgTestid.puzzleEnemy),
  "next Refresh": ts(bgTestid.puzzleNext),
  counter: ".bg-counter",
  tavern: ts(bgTestid.tavern),
  lanes: ".bg-lanes",
  hero: ".bg-seat",
  hand: ts(bgTestid.hand),
  Undo: ts(puzzlesTestid.undo),
  Reset: ts(puzzlesTestid.reset),
  Hint: ts(puzzlesTestid.hint),
  Leave: ts(puzzlesTestid.leave),
  Submit: ts(puzzlesTestid.submit),
  words: ".bg-bar",
};

/** As long as a Hall of Fame hint gets. */
const HINT = "The strongest Unit for sale is not the one that wins here. Read what each of them does before you count its numbers.";

/** Subpixel rounding. */
const SLACK_PX = 1;

const SIZES = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "phone", width: 390, height: 844 },
  { name: "small phone", width: 320, height: 568 },
  { name: "phone on its side", width: 844, height: 390 },
] as const;

/** Narrower than this and a card says nothing. */
const CARD_MIN_PX = 20;

describe("R9974000 a Battlegrounds puzzle's table", () => {
  before(() => {
    cy.wrap(Promise.all([loadWasm(), loadCardTables()]), { log: false, timeout: 60_000 });
  });

  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
  });

  for (const { name, width, height } of SIZES) {
    it(`R9974000 R9975002 fits a ${name} (${String(width)}x${String(height)}), and no part lies over another`, () => {
      cy.viewport(width, height);
      cy.mount(
        <BgPuzzleBoard
          puzzle={{ id: "puzzle", tier: "medium", rating: 1240, puzzle: crowded() }}
          heading="Battlegrounds: Medium puzzle"
          hint={HINT}
          onPlayed={() => undefined}
          tried={null}
          onLeave={() => undefined}
          result={() => null}
        />,
      );
      cy.get(ts(bgTestid.puzzleEnemyCard("units", 5))).should("be.visible");
      cy.document({ log: false }).should((doc) => {
        const boxes = Object.entries(PARTS).map(([part, selector]) => [part, rectOf(must(doc.querySelector(selector), part))] as const);
        for (const [part, box] of boxes) {
          expect(box.width * box.height, `${part} is drawn`).to.be.greaterThan(0);
          expect(box.left, `${part}: left`).to.be.at.least(-SLACK_PX);
          expect(box.top, `${part}: top`).to.be.at.least(-SLACK_PX);
          expect(box.right, `${part}: right`).to.be.at.most(width + SLACK_PX);
          expect(box.bottom, `${part}: bottom`).to.be.at.most(height + SLACK_PX);
        }
        boxes.forEach(([part, box], index) => {
          const inner = new DOMRect(box.left + SLACK_PX, box.top + SLACK_PX, box.width - 2 * SLACK_PX, box.height - 2 * SLACK_PX);
          for (const [other, there] of boxes.slice(index + 1)) expect(overlaps(inner, there), `${part} over ${other}`).to.eq(false);
        });
        for (const part of ["enemy", "next Refresh"]) {
          const frame = rectOf(must(doc.querySelector(PARTS[part] ?? ""), part));
          const cards = [...doc.querySelectorAll(`${PARTS[part] ?? ""} .bg-card`)].map(rectOf);
          expect(cards.length, `${part}: cards`).to.be.greaterThan(4);
          for (const card of cards) {
            expect(card.width, `${part}: a card's width`).to.be.at.least(CARD_MIN_PX);
            expect(card.bottom, `${part}: a card's foot`).to.be.at.most(frame.bottom + SLACK_PX);
            expect(card.right, `${part}: a card's side`).to.be.at.most(frame.right + SLACK_PX);
          }
        }
      });
      evidenceShot(`battlegrounds-puzzle-${name.replaceAll(" ", "-")}`, { capture: "viewport" });

      cy.get(`${ts(bgTestid.puzzleEnemyCard("units", 2))} button`).click();
      cy.get('[role="dialog"]').should("be.visible").and("contain.text", "Gargantuar");
      cy.get("body").type("{esc}");

      // R9975002: the hint is asked for, and its words have all of a dialog.
      cy.get(ts(puzzlesTestid.hint)).click();
      cy.get(ts(puzzlesTestid.hintText)).should("be.visible").and("contain.text", HINT);
      cy.get(ts(puzzlesTestid.hintClose)).click();
      cy.get(ts(puzzlesTestid.hintText)).should("not.exist");
    });
  }
});
