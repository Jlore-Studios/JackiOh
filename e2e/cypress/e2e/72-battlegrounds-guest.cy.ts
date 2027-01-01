// 72: Battlegrounds with no account (SPEC §9.4, §18.13; R10421004). A visitor's browser opens the door signed out,
// passes the one screen and Cloudflare's check (support/guest.ts), and is in an unranked game's first shop.
//
// `POST /api/e2e/battlegrounds` (R9265000) has bots fill the lobby at once and no phase end under a click. The game
// from its shop on is 68's: nothing in it asks who has an account.

import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { apiUrl, E2E_RESEED_PATH, routes, timeouts } from "../../support/config.ts";
import { passGuestScreen } from "../../support/guest.ts";
import { followPlayCard } from "../../support/play.ts";
import { PLAY_BATTLEGROUNDS, ts } from "../../support/testids.ts";

const LONG_MS = 3_600_000;
/** The engine's start in the page and the lobby's on the server, on a slow runner. */
const GAME_TIMEOUT = 60_000;
const SEATS = 8;

function tellClocks(clocks: { phaseMs?: number; fillMs?: number }): void {
  cy.request({ method: "POST", url: apiUrl("/api/e2e/battlegrounds"), body: clocks, timeout: GAME_TIMEOUT }).its("status").should("eq", 200);
}

function reseed(): void {
  cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
}

describe("72 Battlegrounds with no account", () => {
  beforeEach(reseed);
  after(() => {
    tellClocks({});
    reseed();
  });

  it("R10421004 the door, signed out: the one screen, a lobby bots fill, a hero and the first shop", () => {
    tellClocks({ phaseMs: LONG_MS, fillMs: 0 });
    cy.visit(routes.play());
    followPlayCard(PLAY_BATTLEGROUNDS);
    cy.get(ts(bgTestid.queueUnranked), { timeout: GAME_TIMEOUT }).should("be.visible");
    cy.get(ts(bgTestid.ranked)).should("not.exist");
    cy.get(ts(bgTestid.toLeaderboard)).should("not.exist");
    cy.get(ts(bgTestid.queueUnranked)).click();
    passGuestScreen();

    cy.location("pathname", { timeout: GAME_TIMEOUT }).should("match", /^\/battlegrounds\/game\/[^/]+$/u);
    cy.get(ts(bgTestid.heroPick), { timeout: GAME_TIMEOUT }).should("be.visible");
    cy.get(".bg-hero button").first().click();
    cy.get(ts(bgTestid.shop), { timeout: GAME_TIMEOUT }).should("be.visible");
    cy.get('[data-testid^="bg-standing-"]', { timeout: timeouts.view }).should("have.length", SEATS).and("not.contain.text", "Bot");
  });
});
