// BUILD M8, SPEC §9.4: a new account becomes active with no code (R10423000). `e2e-new` gives its birth month and year,
// agrees to the terms, passes Cloudflare's check (support/turnstile.ts stands in for its script) and reaches Play.
// R111's activation grant is the starter cards (R1310000, §14.12): enough for a deck Best of 1 accepts
// (L2, L3, L5, L6; R250, R253), not for a trio's three DECK_SIZE decks of distinct cards (L4).
// R144's reseed runs in `beforeEach`, so each test and each retry starts from an account that has done none of it.

import { STARTER_CARDS } from "../../../apps/web/src/wire/serverConfig.ts";
import { activateTestid, consentTestid } from "../../../apps/web/src/auth/testids.ts";
import {
  E2E_RESEED_PATH,
  accounts,
  apiUrl,
  bearerHeaders,
  constants,
  routes,
  seedFor,
  timeouts,
  type E2EAccount,
} from "../../support/config.ts";
import { mintId } from "../../support/commands.ts";
import { PLAY_HUB, ts } from "../../support/testids.ts";
import { TURNSTILE_PASS, TURNSTILE_SITE_KEY, activate, stubTurnstile } from "../../support/turnstile.ts";

/** The deck the activated account saves and queues: starter cards alone (R1310000). */
const STARTER_DECK_FIXTURE = "10-sign-up-a";

/** Well past the youngest age the check takes (R757000). */
const BIRTH_MONTH = "1";
const BIRTH_YEAR = "1990";

type MeBody = {
  profile: { id: string; status: string };
  emailVerified: boolean;
  ageCheckOwed: boolean;
  termsOwed: boolean;
};

type ErrorBody = { error: { code: string } };

type CatalogBody = { version: string; defs: Record<string, { token: boolean }> };

type CollectionBody = { catalogVersion: string; entries: { cardId: string; quantity: number }[] };

type ReseedBody = { profiles: Record<string, string>; grantedCards: number };

function answerTo<T>(account: E2EAccount, path: string): Cypress.Chainable<Cypress.Response<T>> {
  return cy.request<T>({ method: "GET", url: apiUrl(path), headers: bearerHeaders(account.token), failOnStatusCode: false });
}

/** Sends `turnstileToken`, whatever the answer. */
function tryToken(account: E2EAccount, turnstileToken: string): Cypress.Chainable<Cypress.Response<ErrorBody>> {
  return cy.request<ErrorBody>({
    method: "POST",
    url: apiUrl("/api/account/activate"),
    headers: bearerHeaders(account.token),
    body: { turnstileToken },
    failOnStatusCode: false,
  });
}

function expectStatus(account: E2EAccount, status: string): void {
  answerTo<MeBody>(account, "/api/auth/me").its("body.profile.status").should("eq", status);
}

describe("10 sign up — a new account", () => {
  before(() => {
    expect(seedFor("10-sign-up"), "BUILD M8: every spec sets a seed").to.be.a("string").and.not.eq("");
  });

  beforeEach(() => {
    cy.request<ReseedBody>({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).should((response) => {
      expect(response.status, "R144: an E2E server reseeds on demand").to.eq(200);
      expect(Object.keys(response.body.profiles).length, "every fixture account").to.eq(Object.keys(accounts).length);
    });
  });

  it("R10423000 a new account gives its age, agrees, passes the check and reaches Play, with no code asked", () => {
    const player = accounts.new();
    answerTo<MeBody>(player, "/api/auth/me").should((response) => {
      expect(response.body.profile.status).to.eq("pending");
      expect(response.body.emailVerified, "§9.4 makes a verified email a precondition").to.eq(true);
      expect(response.body.ageCheckOwed).to.eq(true);
      expect(response.body.termsOwed).to.eq(true);
    });
    stubTurnstile();
    cy.intercept("POST", "**/api/account/activate").as("activate");

    // Any gated page leads here.
    cy.visitAs(player, routes.deckbuilder());
    cy.get(ts(consentTestid.birthMonth), { timeout: timeouts.view }).select(BIRTH_MONTH);
    cy.get(ts(consentTestid.birthYear)).select(BIRTH_YEAR);
    cy.get(ts(consentTestid.agree)).check();
    cy.get(ts(consentTestid.submit)).click();

    // The check answers by itself, and its one token is sent once.
    cy.wait("@turnstile");
    cy.wait("@activate").then(({ request, response }) => {
      expect(request.body).to.deep.eq({ turnstileToken: TURNSTILE_PASS });
      expect(response?.statusCode).to.eq(200);
    });
    cy.location("pathname", { timeout: timeouts.view }).should("eq", routes.play());
    cy.get(ts(PLAY_HUB), { timeout: timeouts.view }).should("be.visible");
    cy.get("@activate.all").should("have.length", 1);
    expectStatus(player, "active");
  });

  it("a pending account reaches nothing but the check, and a token that fails activates nothing", () => {
    const player = accounts.pending();
    answerTo<{ siteKey: string | null; paused: boolean }>(player, "/api/account/activation").should((response) => {
      expect(response.status).to.eq(200);
      expect(response.body).to.deep.eq({ siteKey: TURNSTILE_SITE_KEY, paused: false });
    });

    // §9.4 gates collection, saved loadouts (R250, R252), and every queue mode (R257).
    const someId = mintId();
    const gated: { method: "GET" | "PUT" | "DELETE" | "POST"; path: string; body?: Record<string, unknown> }[] = [
      { method: "GET", path: "/api/collection" },
      { method: "GET", path: "/api/decks" },
      { method: "PUT", path: `/api/decks/${someId}`, body: { name: "Gate", cards: [], catalogVersion: "whatever" } },
      { method: "DELETE", path: `/api/decks/${someId}` },
      { method: "PUT", path: `/api/trios/${someId}`, body: { name: "Gate", deckIds: [null, null, null] } },
      { method: "POST", path: "/api/queue", body: { mode: "bo1", deckId: someId } },
      { method: "POST", path: "/api/queue", body: { mode: "random" } },
    ];
    for (const door of gated) {
      cy.request<ErrorBody>({
        method: door.method,
        url: apiUrl(door.path),
        headers: bearerHeaders(player.token),
        body: door.body,
        failOnStatusCode: false,
      }).should((response) => {
        expect(response.status, `§9.4's gate closes ${door.method} ${door.path}`).to.eq(403);
        expect(response.body.error.code, "and says why, without naming a rule").to.eq("account_pending");
      });
    }

    tryToken(player, "not-the-token").should((response) => {
      expect(response.status).to.eq(403);
      expect(response.body.error.code).to.eq("check_failed");
    });
    tryToken(accounts.new(), TURNSTILE_PASS).should((response) => {
      expect(response.status, "a good token before the age check and the terms").to.eq(403);
      expect(response.body.error.code).to.eq("consent_owed");
    });
    expectStatus(player, "pending");
    expectStatus(accounts.new(), "pending");

    stubTurnstile("never");
    cy.visitAs(player, routes.deckbuilder());
    // The redirect is the gate's own read of /api/auth/me (net/gate.ts), just answered as pending.
    // When it never comes, the message names the panel that held the page.
    cy.window().should((win) => {
      const shown = win.document.body.innerText.replace(/\s+/gu, " ").slice(0, 400);
      expect(win.location.pathname, `the gate sends a pending account to /activate; the page shows: ${shown}`).to.eq(
        routes.activate(),
      );
    });
    cy.get(ts(activateTestid.widget)).should("be.visible");
    cy.get(ts(activateTestid.error)).should("not.exist");
    cy.get(ts(activateTestid.paused)).should("not.exist");

    // The old address still leads to it.
    cy.visitAs(player, "/invite");
    cy.location("pathname").should("eq", routes.activate());
  });

  it("R111 — activation grants one copy of each starter card, once, and they make a deck to queue", () => {
    const player = accounts.pending();
    let granted = "";

    activate(player).its("body").should("deep.equal", { status: "active" });
    expectStatus(player, "active");

    // Read R111's grant from the §9.1 ledger: `STARTER_CARDS` (R1310000).
    cy.request<CatalogBody>({ method: "GET", url: apiUrl("/api/catalog") }).then((response) => {
      for (const id of STARTER_CARDS) {
        const def = response.body.defs[id];
        expect(def, `the catalog holds the starter card ${id}`).to.not.eq(undefined);
        expect(def?.token === true, `the starter card ${id} is not a token`).to.eq(false);
      }
    });
    answerTo<CollectionBody>(player, "/api/collection").should((response) => {
      expect(response.status, "the gate is open now").to.eq(200);
      const entries = response.body.entries;
      expect(
        entries.map((entry) => entry.cardId).sort(),
        `R111, R1310000: the grant is the ${String(STARTER_CARDS.length)} starter cards and nothing else`,
      ).to.deep.eq([...STARTER_CARDS].sort());
      for (const entry of entries) {
        expect(
          entry.quantity,
          `R111 grants one copy, which with MAX_COPIES = ${String(constants.MAX_COPIES)} is exactly enough: ${entry.cardId}`,
        ).to.eq(constants.MAX_COPIES);
      }
      granted = JSON.stringify(entries);
    });

    activate(player).its("body").should("deep.equal", { status: "active" });
    cy.then(() => {
      answerTo<CollectionBody>(player, "/api/collection").should((response) => {
        expect(JSON.stringify(response.body.entries), "R111: a second activation grants nothing").to.eq(granted);
      });
    });

    // R253: the granted cards make a deck Best of 1 accepts, L5 (owned) included. The fixture is
    // starter cards alone, which is checked here so a list that moves fails with its own words.
    cy.fixture(`decks/${STARTER_DECK_FIXTURE}.json`).then((raw: { cards: string[] }) => {
      for (const id of raw.cards) {
        expect(STARTER_CARDS, `decks/${STARTER_DECK_FIXTURE}.json holds starter cards only`).to.include(id);
      }
      cy.clearDecks(player)
        .then((catalogVersion) => cy.saveDeck(player, { name: "Deck 1", cards: raw.cards, catalogVersion }))
        .then((deckId) => {
          cy.request<{ status: string; mode: string }>({
            method: "POST",
            url: apiUrl("/api/queue"),
            headers: bearerHeaders(player.token),
            body: { mode: "bo1", deckId },
          }).should((response) => {
            expect(response.status, "R253, R1310000: the starter cards make a deck Best of 1 accepts").to.eq(200);
            expect(response.body.mode).to.eq("bo1");
          });
          cy.request({ method: "DELETE", url: apiUrl("/api/queue"), headers: bearerHeaders(player.token) })
            .its("status")
            .should("eq", 200);
        });
    });

    cy.visitAs(player, routes.deckbuilder());
    cy.location("pathname").should("eq", routes.deckbuilder());
  });
});
