// 61 — the Format picker beside All random and the format a game shows (R6371000; R6368000, R6370000).
// Browser p1 queues through the Play hub's panel; p2 queues over HTTP, as spec 19 does (R143). Core is a format
// of one set, so every card either hand was dealt is Core's; a Random format is drawn by the server on the match
// seed and the board's badge names the one drawn.

import {
  MATCHMAKER_SWEEP_INTERVAL_SECONDS,
  RATING_WINDOW_FULL_AFTER_SECONDS,
  SERIES_POLL_SECONDS,
} from "../../../apps/web/src/wire/serverConfig.ts";
import { TOKEN_NAMES, tokenId } from "../../support/cards.ts";
import { landedOn, openQueuePanel } from "../../support/play.ts";
import {
  E2E_RESEED_PATH,
  accounts,
  apiUrl,
  bearerHeaders,
  constants,
  routes,
  seedFor,
  server,
  timeouts,
  type E2EAccount,
} from "../../support/config.ts";
import { MATCH_FORMAT, PLAY_FORMAT, PLAY_QUEUE, PLAY_STATUS, handCardId, ts } from "../../support/testids.ts";

const MS_PER_SECOND = 1000;

/** Allow the rating window to reach MAX_FAIR_GAP (R640001), a sweep, a poll and a render, as spec 19 does. */
const PAIRING_TIMEOUT_MS =
  (RATING_WINDOW_FULL_AFTER_SECONDS + MATCHMAKER_SWEEP_INTERVAL_SECONDS + SERIES_POLL_SECONDS) * MS_PER_SECOND +
  timeouts.view;

/** R245: tokens are the only hand cards not from a deck. */
const TOKEN_IDS: ReadonlySet<string> = new Set(Object.keys(TOKEN_NAMES).map((index) => tokenId(index)));

const MATCH_PATH = /^\/match\/([^/]+)$/;
const SEAT_TWO = "seat-two";

/** The ids `FORMAT_TABLE` writes. */
const FORMAT_IDS = ["core", "classic", "meditative", "stinkyscape"];

type EnqueueBody = { ticketId: string; status: string; matchId: string | null; seriesId: string | null; mode: string };

const HAND_CARD = `[data-testid^="${handCardId("")}"]`;

function enqueue(account: E2EAccount, body: Record<string, unknown>): Cypress.Chainable<Cypress.Response<EnqueueBody>> {
  return cy.request<EnqueueBody>({ method: "POST", url: apiUrl("/api/queue"), headers: bearerHeaders(account.token), body });
}

function browserHand(): Cypress.Chainable<string[]> {
  return cy
    .get(HAND_CARD, { timeout: timeouts.view })
    .should("have.length.at.least", constants.OPENING_DRAW[0])
    .then(($cards) => $cards.map((_index, element) => element.getAttribute("data-def-id") ?? "").get());
}

/** The Play hub's All random panel, with the Format picked to `format` (or left at All sets). */
function queueAs(account: E2EAccount, format: string | null): void {
  cy.visitAs(account, routes.play());
  openQueuePanel("random");
  if (format !== null) cy.get(ts(PLAY_FORMAT), { timeout: timeouts.view }).select(format);
  cy.get(ts(PLAY_QUEUE), { timeout: timeouts.view }).should("not.be.disabled").click();
  cy.get(ts(PLAY_STATUS), { timeout: timeouts.view }).should("be.visible");
}

describe("61 formats — the Format picker beside All random, and the badge a game wears", () => {
  beforeEach(() => {
    cy.freeAccount(accounts.p1());
    cy.freeAccount(accounts.p2());
    // R144: both fixture accounts back at the starting rating, so pairing never waits on a widened window.
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });

  it("two clients queue in Core: every card dealt is Core's, and the board's badge says Core (R6368000, R6370000)", () => {
    const seed = seedFor("61-core");
    const seatOne = accounts.p1();
    const seatTwo = accounts.p2();

    cy.clearDecks(seatOne);
    cy.clearDecks(seatTwo);
    queueAs(seatOne, "core");

    cy.then(() => {
      enqueue(seatTwo, { mode: "random", format: "core", seed }).should((response) => {
        expect(response.status, "a Core ticket is queued with no deck at all").to.eq(200);
        expect(response.body.mode).to.eq("random");
      });
      cy.stayQueued(seatTwo, SERIES_POLL_SECONDS * MS_PER_SECOND);
    });

    landedOn(MATCH_PATH, PAIRING_TIMEOUT_MS).then((matchId) => {
      cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: seatTwo.token, matchId }).then((result) => {
        const you = (result.view?.you ?? {}) as { hand?: { defId?: string }[] };
        const hand = (you.hand ?? []).map((card) => card.defId ?? "").filter((id) => !TOKEN_IDS.has(id));
        expect(hand.length, "seat two was dealt a deck and drew from it").to.be.at.least(constants.OPENING_DRAW[0]);
        for (const id of hand) expect(id, "seat two's card is Core's").to.match(/^core-\d{3}$/);
      });
    });
    browserHand().then((hand) => {
      const drawn = hand.filter((id) => !TOKEN_IDS.has(id));
      expect(drawn.length).to.be.at.least(constants.OPENING_DRAW[0]);
      for (const id of drawn) expect(id, "the browser's card is Core's").to.match(/^core-\d{3}$/);
    });
    cy.get(ts(MATCH_FORMAT), { timeout: timeouts.view }).should("have.attr", "data-format", "core").and("contain.text", "Core");
  });

  it("two clients on Random format are dealt one format the server drew, and the board's badge names it (R6368000)", () => {
    const seed = seedFor("61-random");
    const seatOne = accounts.p1();
    const seatTwo = accounts.p2();

    cy.clearDecks(seatOne);
    cy.clearDecks(seatTwo);
    queueAs(seatOne, "random");

    cy.then(() => {
      enqueue(seatTwo, { mode: "random", format: "random", seed }).should((response) => {
        expect(response.status, "a Random-format ticket is queued with no deck at all").to.eq(200);
      });
      cy.stayQueued(seatTwo, SERIES_POLL_SECONDS * MS_PER_SECOND);
    });

    landedOn(MATCH_PATH, PAIRING_TIMEOUT_MS);
    browserHand();
    cy.get(ts(MATCH_FORMAT), { timeout: timeouts.view })
      .should("exist")
      .invoke("attr", "data-format")
      .then((drawn) => {
        expect(FORMAT_IDS, "the badge names a format of the table, never random or all").to.include(drawn);
      });
  });
});
