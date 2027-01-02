// 73: a Battlegrounds puzzle (issue #9974; SPEC §17.12, §18.15): from the Puzzles tab a signed-in player picks
// Battlegrounds' side, opens Infinite, plays the shop turn on the mode's own tavern, submits, watches the fight and reads
// the solve and the rating it moved; the tab then shows that rating beside the card game's.
//
// Networked (`E2E=1 cargo run --release -p jackioh-server`). `POST /api/e2e/puzzles` with `battlegrounds` stocks one Easy
// puzzle, new each time, and answers its winning line, which the spec plays by clicks (`support/battlegroundsPuzzles.ts`). R144's
// reseed runs before each test.

import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { puzzlesTestid } from "../../../apps/web/src/puzzles/testids.ts";
import { solveBgPuzzle, stockBgPuzzle } from "../../support/battlegroundsPuzzles.ts";
import { accounts, apiUrl, E2E_RESEED_PATH, timeouts } from "../../support/config.ts";
import { visitPuzzles } from "../../support/puzzles.ts";
import { ts } from "../../support/testids.ts";

/** An answer reaches the server, which fights it a hundred times, and its fight is set up in the page. */
const JUDGE_TIMEOUT = 20_000;

describe("73 Battlegrounds puzzles", () => {
  const player = accounts.p1();

  beforeEach(() => {
    cy.freeAccount(player);
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });

  it("R9974001 R9974000 solves one picked in the Puzzles tab, sees its fight and has the rating moved", () => {
    stockBgPuzzle(player).then((lines) => {
      visitPuzzles(player, "/puzzles");
      cy.get(ts(puzzlesTestid.side("battlegrounds")), { timeout: timeouts.view }).click().should("have.attr", "aria-pressed", "true");
      cy.get(ts(puzzlesTestid.tier("easy"))).click();
      cy.get(ts(puzzlesTestid.infinite)).click();

      solveBgPuzzle(lines);
      cy.get(ts(bgTestid.skip), { timeout: JUDGE_TIMEOUT }).click();
      cy.get(ts(bgTestid.fight), { timeout: JUDGE_TIMEOUT }).should("be.visible");
      cy.get(ts(bgTestid.next)).click();
      cy.get(ts(puzzlesTestid.result), { timeout: JUDGE_TIMEOUT }).should("be.visible").and("contain.text", "Solved!").and("contain.text", "100 of 100");
      cy.get(ts(puzzlesTestid.resultRating))
        .should("contain.text", "Your puzzle rating")
        .invoke("text")
        .then((moved) => {
          const after = moved.split(" to ")[1]?.split(" (")[0] ?? "";
          expect(after, `the rating in "${moved}"`).to.not.eq("");
          visitPuzzles(player, "/puzzles");
          // The choice is kept on the device, and the card game's rating has not moved.
          cy.get(ts(puzzlesTestid.side("battlegrounds")), { timeout: timeouts.view }).should("have.attr", "aria-pressed", "true").and("contain.text", after);
          cy.get(ts(puzzlesTestid.side("cards"))).should("not.contain.text", after);
        });
    });
  });
});
