// 68 — Battlegrounds against the server (issue #9265; SPEC §18): a custom lobby of one person and three bots, from the
// Play hub's card through the door, the lobby, the hero pick, the shops and the fights to the places and back to the
// lobby; then a ranked game that bots fill, from the queue to a second shop, given up there, and the rating it moves.
// `66-battlegrounds.cy.ts` holds the same screens to their layout, with no server.
//
// Networked (`E2E=1 cargo run --release -p jackioh-server`). `POST /api/e2e/battlegrounds` (R9265000) sets the server's
// clocks: long enough that no phase ends under a click, but where the spec watches one end by itself. Nothing here
// names a card or a hero, and everything waits for a state, never for a time. A press waits until the server would take
// it (`roomToAct`), since a page driven this fast can pass R9265002's limit. R144's reseed runs before each test.

import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { lobbyTestid } from "../../../apps/web/src/lobby/testids.ts";
import { BG_ACTIONS_PER_SECOND } from "../../../apps/web/src/wire/serverConfig.ts";
import { accounts, apiUrl, E2E_RESEED_PATH, preferReducedMotion, routes, timeouts } from "../../support/config.ts";
import { followPlayCard } from "../../support/play.ts";
import { PLAY_BATTLEGROUNDS, ts } from "../../support/testids.ts";

/** `POST /api/e2e/battlegrounds` (crates/server/src/battlegrounds/e2e.rs). */
const E2E_BATTLEGROUNDS_PATH = "/api/e2e/battlegrounds";
const GAME_SOCKET = "/ws/battlegrounds";

/** An hour: longer than the spec, so only Ready ends a phase. */
const LONG_MS = 3_600_000;
/** A phase the spec lets run out. */
const SHORT_MS = 1_500;

/** A round's fights on the server and the engine's start in the page, on a slow runner. */
const ROUND_TIMEOUT = 60_000;
/** The seats of the custom lobby: few, so the game is short. */
const SEATS = 4;
const RANKED_SEATS = 8;
/** The rounds the person buys a Unit in. */
const BUYING_ROUNDS = 5;
/** The round whose end, and the next one's shop, are left to the clock. */
const WATCHED_ROUND = 2;
/** `BG_ROUNDS_MAX` of crates/run/src/config.rs. */
const ROUNDS_MOST = 30;

const GAME_PATH = /^\/battlegrounds\/game\/[^/]+$/u;
const LOBBY_PATH = /^\/battlegrounds\/lobby\/([^/]+)$/u;

const player = accounts.p1();

/** Left out, a clock is the mode's own. */
function tellClocks(clocks: { phaseMs?: number; fillMs?: number }): void {
  cy.request({ method: "POST", url: apiUrl(E2E_BATTLEGROUNDS_PATH), body: clocks, timeout: ROUND_TIMEOUT }).its("status").should("eq", 200);
}

/** The page's actions of the game: the nonces with no answer yet, and when the others had theirs. */
const sent = { unanswered: new Set<string>(), answered: [] as number[] };

function watchActions(win: Cypress.AUTWindow): void {
  Object.assign(sent, { unanswered: new Set(), answered: [] });
  win.WebSocket = new Proxy(win.WebSocket, {
    construct(target, args) {
      const socket = Reflect.construct(target, args) as WebSocket;
      if (!socket.url.includes(GAME_SOCKET)) return socket;
      const send = socket.send.bind(socket);
      socket.send = (data) => {
        const { nonce } = JSON.parse(String(data)) as { nonce?: string };
        if (nonce !== undefined) sent.unanswered.add(nonce);
        send(data);
      };
      socket.addEventListener("message", ({ data }) => {
        const { nonce, code } = JSON.parse(String(data)) as { nonce?: string; code?: string };
        // Thrown, it fails the test here and not where a wait runs out.
        if (code === "rate_limited") throw new Error("The server refused an action as rate_limited: the spec presses too fast");
        if (nonce !== undefined && sent.unanswered.delete(nonce)) sent.answered.push(Date.now());
      });
      return socket;
    },
  });
}

/** Whether the server would take one more action now. It counts one before it answers it. */
function hasRoom(): boolean {
  return sent.unanswered.size + sent.answered.filter((at) => at >= Date.now() - 1_000).length < BG_ACTIONS_PER_SECOND;
}

function roomToAct(): void {
  cy.wrap(sent, { log: false }).should(() => {
    expect(hasRoom(), "the server would take an action").to.eq(true);
  });
}

/** The door, from the Play hub's card. */
function openDoor(): void {
  cy.visitAs(player, routes.play(), {
    onBeforeLoad: (win) => {
      preferReducedMotion(win);
      watchActions(win);
    },
  });
  followPlayCard(PLAY_BATTLEGROUNDS);
  cy.get(ts(bgTestid.door), { timeout: timeouts.view }).should("be.visible");
  cy.location("pathname").should("eq", "/battlegrounds");
}

/** In the game the server started, and past its hero pick. */
function pickAnyHero(): void {
  cy.location("pathname", { timeout: ROUND_TIMEOUT }).should("match", GAME_PATH);
  cy.get(ts(bgTestid.heroPick), { timeout: ROUND_TIMEOUT }).should("be.visible");
  cy.get(".bg-hero").should("have.length", 4);
  cy.get(".bg-hero button").first().click();
}

/** The round of the shop shown, or 0 while there is none. */
function shopRound($body: JQuery): number {
  return Number(/\d+/u.exec($body.find(`${ts(bgTestid.shop)} h1`).text())?.[0] ?? 0);
}

/**
 * Waits for a shop after `round`'s, or the person's place, and yields the round of it, 0 for the place. A fight on
 * the way is skipped, and a shop the clock may be about to end is left: their buttons go by themselves, so they are
 * pressed while they are there.
 */
function afterRound(round: number): Cypress.Chainable<number> {
  return cy
    .get("body", { timeout: ROUND_TIMEOUT })
    .should(($body) => {
      const late = shopRound($body) === round ? [bgTestid.ready] : [];
      if (hasRoom()) for (const id of [bgTestid.skip, bgTestid.next, ...late]) $body.find(`${ts(id)}:not(:disabled)`).get(0)?.click();
      const out = $body.find(ts(bgTestid.place)).length > 0;
      expect(out || shopRound($body) > round, `round ${String(round)} is over`).to.eq(true);
    })
    .then(($body) => ($body.find(ts(bgTestid.place)).length > 0 ? 0 : shopRound($body)));
}

/** Takes the first of each augment pick and find that lies over the shop. A pick may give a find. */
function answerPicks(left = 5): void {
  cy.get("body").then(($body) => {
    const picks: [string, string][] = [
      [ts(bgTestid.augments), ".button-primary"],
      [ts(bgTestid.find), ".bg-card"],
    ];
    const open = picks.find(([pick]) => $body.find(pick).length > 0);
    if (open === undefined) return;
    expect(left, "the picks end").to.be.greaterThan(0);
    const [pick, option] = open;
    const first = $body.find(`${pick} ${option}`).first().attr("data-testid") ?? "";
    roomToAct();
    cy.get(ts(first)).click();
    cy.get(ts(first)).should("not.exist");
    answerPicks(left - 1);
  });
}

/** Whether `$body` shows a refusal. */
const refused = ($body: JQuery): boolean => $body.find(ts(bgTestid.refusal)).length > 0;

/** Buys the first card for sale and, if it is a Unit and a lane is free, plays it. A hero or a round may not allow either. */
function buyAndPlay(): void {
  cy.get("body").then(($body) => {
    const card = $body.find(`${ts(bgTestid.tavern)} .bg-card`).first().attr("data-testid");
    if (card === undefined) return;
    cy.get(ts(card)).click();
    roomToAct();
    cy.get(ts(bgTestid.buy)).click();
    cy.get("body", { timeout: timeouts.view }).should(($now) => {
      expect($now.find(`${ts(bgTestid.tavern)} ${ts(card)}`).length === 0 || refused($now), "bought, or refused in words").to.eq(true);
    });
    answerPicks();
    cy.get("body").then(($now) => {
      if ($now.find(`${ts(bgTestid.hand)} ${ts(card)}`).length > 0) playUnit(card);
    });
  });
}

function playUnit(card: string): void {
  cy.get(`${ts(bgTestid.hand)} ${ts(card)}`).click();
  cy.get("body").then(($body) => {
    const lane = [1, 2, 3, 4, 5].find((at) => $body.find(`${ts(bgTestid.zone("units", at))} .bg-card`).length === 0);
    // Only a Unit may stand in a lane of Units; put down again, the card asks for nothing.
    if (lane === undefined || $body.find(`${ts(bgTestid.zone("units", lane))}[data-legal="true"]`).length === 0) {
      cy.get(`${ts(bgTestid.hand)} ${ts(card)}`).click();
      return;
    }
    roomToAct();
    cy.get(ts(bgTestid.zone("units", lane))).click();
    // Its Cry may ask for a Unit first.
    cy.get("body", { timeout: timeouts.view }).should(($now) => {
      expect($now.find(`${ts(bgTestid.hand)} ${ts(card)}`).length === 0 || $now.find(ts(bgTestid.cancel)).length > 0, "played, or asks for a Unit").to.eq(true);
    });
    cy.get("body").then(($now) => {
      if ($now.find(ts(bgTestid.cancel)).length === 0) return;
      roomToAct();
      cy.get('.bg-card[data-legal="true"]').first().click();
    });
    cy.get(`${ts(bgTestid.hand)} ${ts(card)}`, { timeout: timeouts.view }).should("not.exist");
    answerPicks();
  });
}

/** One round, from its shop to the next one's; yields what `afterRound` does. */
function playRound(round: number): Cypress.Chainable<number> {
  answerPicks();
  if (round <= BUYING_ROUNDS) buyAndPlay();
  roomToAct();
  if (round !== WATCHED_ROUND) {
    cy.get(ts(bgTestid.ready)).click();
    return afterRound(round);
  }
  // Ready ends this shop; the fight and the next shop then end by the server's clock, with nothing pressed.
  tellClocks({ phaseMs: SHORT_MS });
  cy.get(ts(bgTestid.ready)).click();
  cy.get("body", { timeout: ROUND_TIMEOUT }).should(($body) => {
    expect(shopRound($body), "the round the clock comes to").to.be.greaterThan(round + 1);
  });
  tellClocks({ phaseMs: LONG_MS });
  // The shop shown may still have the short clock; the one after it has the long one.
  return cy.get("body").then(($body) => afterRound(shopRound($body)));
}

/** From `round`'s shop to the person's place. */
function playOut(round: number): void {
  expect(round, "the round").to.be.at.most(ROUNDS_MOST);
  playRound(round).then((next) => {
    if (next > 0) playOut(next);
  });
}

/** Everyone's place, best first, each once. */
function expectPlaces(seats: number): void {
  cy.get(ts(bgTestid.places), { timeout: ROUND_TIMEOUT }).should("be.visible");
  cy.get('.bg-placed__place [aria-hidden="true"]').should(($places) => {
    expect($places.toArray().map((place) => place.textContent), "the places").to.deep.eq(Array.from({ length: seats }, (_, index) => String(index + 1)));
  });
  cy.get('.bg-placed[data-self="true"]').should("have.length", 1);
}

describe("68 Battlegrounds online", () => {
  beforeEach(() => {
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });
  after(() => {
    tellClocks({});
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
  });

  it("R9258003 plays a custom lobby of one person and bots from the door to the places and back", () => {
    tellClocks({ phaseMs: LONG_MS });
    openDoor();
    cy.get(ts(bgTestid.createLobby)).click();
    cy.location("pathname", { timeout: timeouts.view }).should("match", LOBBY_PATH);
    cy.get(ts(lobbyTestid.code), { timeout: timeouts.view }).should("be.visible");
    cy.get(ts(bgTestid.lobbySeats)).select(String(SEATS));
    cy.get('[data-testid^="bg-lobby-seat-"]').should("have.length", SEATS);
    cy.get(ts(bgTestid.lobbyStart)).should("be.disabled");
    cy.get(ts(bgTestid.lobbyFill)).click();
    cy.get('[data-seat="bot"]', { timeout: timeouts.view }).should("have.length", SEATS - 1);
    cy.get(ts(bgTestid.lobbyReady)).should("not.be.disabled").click();
    cy.get('[data-seat="person"][data-ready="true"]', { timeout: timeouts.view }).should("have.length", 1);
    cy.location("pathname").then((lobby) => {
      cy.get(ts(bgTestid.lobbyStart)).should("not.be.disabled").click();

      pickAnyHero();
      afterRound(0).then(playOut);

      // The bots play the rest at once; a custom lobby's say what they are (R9258002).
      expectPlaces(SEATS);
      cy.get(".bg-placed").filter(':contains("Bot")').should("have.length", SEATS - 1);
      cy.get('.bg-placed[data-self="true"] .bg-card').should("have.length.at.least", 1);
      cy.get(ts(bgTestid.ratingChange)).should("not.exist");

      // The lobby is open again, as it was but for Ready.
      cy.get(ts(bgTestid.again), { timeout: timeouts.view }).click();
      cy.location("pathname").should("eq", lobby);
      cy.get('[data-seat="person"][data-ready="false"]', { timeout: timeouts.view }).should("have.length", 1);
      cy.get('[data-seat="bot"]').should("have.length", SEATS - 1);
      cy.get(ts(bgTestid.lobbyGame)).should("not.exist");
      cy.get(ts(bgTestid.lobbyReady)).should("not.be.disabled").click();
      cy.get(ts(bgTestid.lobbyStart), { timeout: timeouts.view }).should("not.be.disabled");
      cy.get(ts(bgTestid.lobbyLeave)).click();
      cy.get(ts(bgTestid.createLobby), { timeout: timeouts.view }).should("be.visible");
    });
  });

  it("R9257000, R9257001 plays a ranked game that bots fill, and its end moves the rating", () => {
    // The bots are made, and not due while the wait is looked at.
    tellClocks({ phaseMs: LONG_MS, fillMs: LONG_MS });
    openDoor();
    cy.get(ts(bgTestid.rating)).should("contain.text", "Games this season: 0");
    cy.get(ts(bgTestid.queue)).should("not.be.disabled").click();
    cy.get(ts(bgTestid.queueStatus), { timeout: timeouts.view }).should("contain.text", "We'll take you to your game");
    cy.get(ts(bgTestid.queue)).should("be.disabled");
    tellClocks({ phaseMs: LONG_MS, fillMs: 0 });

    pickAnyHero();
    cy.get(ts(bgTestid.standings), { timeout: ROUND_TIMEOUT }).should("exist");
    cy.get('[data-testid^="bg-standing-"]').should("have.length", RANKED_SEATS).and("not.contain.text", "Bot");
    afterRound(0).then((first) => {
      playRound(first).then((second) => {
        expect(second, "one fight puts nobody out").to.eq(first + 1);
      });
    });
    answerPicks();

    // Given up, the person is last and the others play on without them.
    cy.get(ts(bgTestid.wayOut)).click();
    cy.get(ts(bgTestid.leaveDialog)).should("be.visible");
    roomToAct();
    cy.get(ts(bgTestid.giveUp)).click();
    expectPlaces(RANKED_SEATS);
    cy.get(".bg-placed").last().should("have.attr", "data-self", "true");
    // BG1: no ranked screen says which seats were bots'.
    cy.get(ts(bgTestid.places)).should("not.contain.text", "Bot");
    cy.get(ts(bgTestid.ratingChange), { timeout: ROUND_TIMEOUT }).then(($change) => {
      expect(Number($change.attr("data-change")), "the last place's change").to.be.lessThan(0);
      const [rating = ""] = /[\d,]+/u.exec($change.text()) ?? [];
      cy.get(ts(bgTestid.leave)).click();
      cy.get(ts(bgTestid.rating), { timeout: timeouts.view }).should("contain.text", "Games this season: 1").find("strong").should("have.text", rating);
    });
  });
});
