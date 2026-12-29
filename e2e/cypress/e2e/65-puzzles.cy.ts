// 65 — the Puzzles (issue #8367; SPEC §17): from the Play hub's card, a signed-in player solves an Infinite puzzle,
// the day's Easy Daily and a Hall of Fame puzzle; plays a solo Rush to its three strikes; and plays a rated Rush
// battle no one else joins, so a simulated opponent takes the seat. The leaderboards count each.
//
// Networked (`E2E=1 cargo run --release -p jackioh-server`). `POST /api/e2e/puzzles` stocks puzzles of fixed seeds and
// answers their winning lines, which the spec plays by clicking the board (`support/puzzles.ts`). It also puts the
// player one game short of the rating boards and shortens the battle. R144's reseed runs before each test, so
// each starts from a player who has solved nothing.

import { puzzlesTestid } from "../../../apps/web/src/puzzles/testids.ts";
import { RUSH_BATTLE_POLL_MS, RUSH_GRACE_MS, RUSH_STRIKES } from "../../../apps/web/src/wire/serverConfig.ts";
import { accounts, apiUrl, E2E_RESEED_PATH, routes, timeouts } from "../../support/config.ts";
import { expectOwnRow, failPuzzle, solvePuzzle, stockPuzzles, visitPuzzles } from "../../support/puzzles.ts";
import { followPlayCard } from "../../support/play.ts";
import { PLAY_PUZZLES, ts } from "../../support/testids.ts";

/** Time to solve one puzzle on a slow runner, and short enough to wait out. */
const BATTLE_MS = 45_000;

/** The queue's 15 s wait for another player, then the countdown's 5 s, with the client's polls between. */
const FIND_TIMEOUT = 45_000;

const BATTLE_END_TIMEOUT = BATTLE_MS + RUSH_GRACE_MS + 2 * RUSH_BATTLE_POLL_MS + timeouts.view;

/** An answer reaches the server and comes back judged. */
const JUDGE_TIMEOUT = 20_000;

function expectSolved(): void {
  cy.get(ts(puzzlesTestid.result), { timeout: JUDGE_TIMEOUT }).should("be.visible").and("contain.text", "Solved!");
}

describe("65 Puzzles", () => {
  const player = accounts.p1();

  beforeEach(() => {
    cy.freeAccount(player);
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });

  it("solves an Infinite, a Daily and a Hall of Fame puzzle, each counted on the leaderboards", () => {
    stockPuzzles(player).then((lines) => {
      visitPuzzles(player, routes.play());
      followPlayCard(PLAY_PUZZLES);
      cy.get(ts(puzzlesTestid.hub), { timeout: timeouts.view }).should("exist");
      cy.location("pathname").should("eq", "/puzzles");

      // The hub's tier first: Infinite starts at once.
      cy.get(ts(puzzlesTestid.tier("easy")), { timeout: timeouts.view }).click();
      cy.get(ts(puzzlesTestid.infinite)).click();
      solvePuzzle(lines);
      expectSolved();
      cy.get(ts(puzzlesTestid.resultRating), { timeout: JUDGE_TIMEOUT }).should("contain.text", "Your puzzle rating");

      visitPuzzles(player, "/puzzles/daily");
      cy.get(ts(puzzlesTestid.dailyTier("easy")), { timeout: timeouts.view }).should("not.be.disabled").click();
      solvePuzzle(lines);
      expectSolved();
      cy.get(ts(puzzlesTestid.resultRating), { timeout: JUDGE_TIMEOUT }).should("exist");

      visitPuzzles(player, "/puzzles/hall-of-fame");
      cy.get(ts(puzzlesTestid.hallPuzzle("hof-01")), { timeout: timeouts.view }).click();
      solvePuzzle(lines);
      expectSolved();
      // R8366002: the solution is offered once the solve has counted.
      cy.get(ts(puzzlesTestid.solution), { timeout: JUDGE_TIMEOUT }).should("exist");
      visitPuzzles(player, "/puzzles/hall-of-fame");
      cy.get(ts(puzzlesTestid.hallSolved), { timeout: timeouts.view }).should("contain.text", "1");

      expectOwnRow(player, "solved", "all", 3);
      expectOwnRow(player, "daily", "easy", 1);
      expectOwnRow(player, "rating", "all");
    });
  });

  it("plays a solo Rush to its last strike, counted on the leaderboards", () => {
    stockPuzzles(player).then((lines) => {
      visitPuzzles(player, "/puzzles/rush");
      cy.get(ts(puzzlesTestid.rushStart("easy")), { timeout: timeouts.view }).click();
      solvePuzzle(lines);
      cy.get(ts(puzzlesTestid.rushLast), { timeout: JUDGE_TIMEOUT }).should("exist");
      cy.get(ts(puzzlesTestid.rushScore)).should("have.text", "Solved: 1");
      for (let strike = 1; strike <= RUSH_STRIKES; strike += 1) {
        failPuzzle();
        cy.get(ts(puzzlesTestid.rushStrikes), { timeout: JUDGE_TIMEOUT }).should("have.text", `Strikes: ${String(strike)} of ${String(RUSH_STRIKES)}`);
      }
      cy.get(ts(puzzlesTestid.rushEnd), { timeout: JUDGE_TIMEOUT }).should("be.visible");
      cy.get(`${ts(puzzlesTestid.rushEnd)} ${ts(puzzlesTestid.rushScore)}`).should("have.text", "Solved: 1");
      expectOwnRow(player, "rush", "easy", 1);
    });
  });

  it("plays a rated Rush battle a simulated opponent fills, counted on the leaderboards", () => {
    stockPuzzles(player, BATTLE_MS).then((lines) => {
      visitPuzzles(player, "/puzzles/battle");
      cy.get(ts(puzzlesTestid.battleFind), { timeout: timeouts.view }).click();
      cy.get(ts(puzzlesTestid.battleQueue)).should("be.visible");
      cy.get(ts(puzzlesTestid.battleRival), { timeout: FIND_TIMEOUT }).should("exist");
      solvePuzzle(lines);
      cy.get(ts(puzzlesTestid.battleResult), { timeout: BATTLE_END_TIMEOUT })
        .should("be.visible")
        .and("have.attr", "data-result")
        .and("match", /^(win|loss|draw)$/);
      cy.get(ts(puzzlesTestid.battleRating)).should("contain.text", "Your battle rating");
      expectOwnRow(player, "battle", "all");
    });
  });
});
