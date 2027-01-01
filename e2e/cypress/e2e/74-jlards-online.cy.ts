// 74: Jlore Jlards between two seats on a real server (issue #10380; SPEC §19, docs/jlore-jlards.md JJ9, JJ12).
// Networked (`E2E=1 cargo run --release -p jackioh-server`). Seat one is the browser; Cypress drives one, so seat two is
// a socket of its own on the same server (`cy.wsPlayer`), which sends what a second browser's client would.
//
// Ranked: from the mode's door through the queue to a game, two turns of it queued on the opponent's, to the result and
// the rating it moves. Nothing queued reaches the server before the turn it is for: seat two's view shows no purchase.
// In a private room: a connection dropped with moves queued keeps them, and one that comes back after the turn began
// runs them; and a turn the server's clock ends (§19, R79) starts the queue as one ended by hand does.

import { jlardsTestid } from "../../../apps/web/src/jlards/testids.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { TURN_CLOCK_STEP_SECONDS } from "../../../apps/web/src/wire/serverConfig.ts";
import { accounts, apiUrl, bearerHeaders, E2E_RESEED_PATH, preferReducedMotion, routes, seedFor, server, timeouts } from "../../support/config.ts";
import { END_TURN, expectQueuing, queueCopperTurn, setJlardsOpen } from "../../support/jlards.ts";
import { MS_PER_SECOND, PAIRING_TIMEOUT_MS, SEAT_TWO, enqueue, read, seatTwoConcedes, type JoinBody } from "../../support/online.ts";
import { landedOn } from "../../support/play.ts";
import { ts } from "../../support/testids.ts";

const MATCH_PATH = /^\/match\/([^/]+)$/u;
const GAME_SOCKET = "/ws/match";
/** Nothing listens here, so a socket sent to it fails as one does with no network. */
const DEAD_SOCKET = "ws://localhost:9/";

const one = accounts.p1();
const two = accounts.p2();

/** The page's game sockets, and whether a new one reaches the server. */
const wire = { opened: [] as WebSocket[], down: false, refused: 0 };

function watchSockets(win: Cypress.AUTWindow): void {
  preferReducedMotion(win);
  Object.assign(wire, { opened: [], down: false, refused: 0 });
  win.WebSocket = new Proxy(win.WebSocket, {
    construct(target, args: [string, ...unknown[]]) {
      if (!String(args[0]).includes(GAME_SOCKET)) return Reflect.construct(target, args) as WebSocket;
      if (wire.down) {
        wire.refused += 1;
        return Reflect.construct(target, [DEAD_SOCKET]) as WebSocket;
      }
      const socket = Reflect.construct(target, args) as WebSocket;
      wire.opened.push(socket);
      return socket;
    },
  });
}

/** Closes the page's game socket, as a lost connection does; with `down`, none after it gets through. */
function dropConnection(down: boolean): void {
  cy.then(() => {
    wire.down = down;
    wire.opened.at(-1)?.close();
  });
}

/** A game socket past the first `had`, open. */
function expectReconnected(had: number): void {
  cy.wrap(wire, { log: false, timeout: timeouts.view }).should(({ opened }) => {
    expect(opened.length, "a new game socket").to.be.greaterThan(had);
    expect(opened.at(-1)?.readyState, "the new socket is open").to.eq(WebSocket.OPEN);
  });
}

type Seen = { turn: number; active: string; jlards?: { opponent: { bought: unknown[] } } };

/** What seat two's client was last sent. */
function seatTwoSees(): Cypress.Chainable<Seen> {
  return cy.wsPlayer({ action: "view", name: SEAT_TWO }).then(({ view }) => view as unknown as Seen);
}

function boughtBySeatOne(seen: Seen): number {
  expect(seen.jlards, "a view of Jlore Jlards").to.not.eq(undefined);
  return seen.jlards?.opponent.bought.length ?? -1;
}

function seatTwoJoins(matchId: string): void {
  cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: two.token, matchId }).its("view").should("be.an", "object");
}

function seatTwoEndsTurn(): void {
  cy.wsPlayer({ action: "send", name: SEAT_TWO, body: { type: "endTurn", playerId: "p2" } });
}

function board(): Cypress.Chainable<JQuery<HTMLElement>> {
  return cy.get(ts(gameTestid.board), { timeout: timeouts.view });
}

/** The board is up and it is seat two's turn: seat one's first is ended by hand if the seed gave it that. */
function onSeatTwosTurn(): void {
  board().should("have.attr", "data-phase", "main").then(($board) => {
    if ($board.attr("data-active") === "you") pressEndTurn();
  });
  cy.wsPlayer({ action: "awaitView", name: SEAT_TWO, where: { active: "p2", phase: "main" } });
  board().should("have.attr", "data-active", "opponent");
}

/** End turn by hand, and once more where it asks. */
function pressEndTurn(): void {
  cy.get(END_TURN).should("not.be.disabled").click();
  board().then(($board) => {
    if ($board.attr("data-active") === "you" && $board.find(`${END_TURN}[data-confirm="armed"]`).length > 0) cy.get(END_TURN).click();
  });
}

/** Queues a turn on seat two's, lets `endTheirs` end that, and holds the queue to having played it whole. */
function runQueuedTurn(endTheirs: () => void, timeout: number = timeouts.view): void {
  seatTwoSees().then((before) => {
    queueCopperTurn();
    seatTwoSees().then((waiting) => {
      expect(waiting, "nothing of the queue reached seat two").to.deep.eq(before);
    });
    endTheirs();
    // Seat one's turn went by, and it is seat two's again.
    cy.get(`${ts(gameTestid.board)}[data-turn="${String(before.turn + 2)}"]`, { timeout }).should("have.attr", "data-active", "opponent");
    expectQueuing(0);
    cy.wsPlayer({ action: "awaitView", name: SEAT_TWO, where: { active: "p2", turnAtLeast: before.turn + 2 } }).then(({ view }) => {
      expect(boughtBySeatOne(view as unknown as Seen), "the queued Copper was bought").to.eq(boughtBySeatOne(before) + 1);
    });
  });
}

/** A private room of the mode, seat one the browser. */
function roomGame(seed: string): void {
  cy.request<{ code: string }>({ method: "POST", url: apiUrl("/api/rooms"), headers: bearerHeaders(one.token), body: { mode: "jlards", seed, seat: "p1" } }).then(({ body: room }) => {
    cy.request<JoinBody>({ method: "POST", url: apiUrl(`/api/rooms/${room.code}/join`), headers: bearerHeaders(two.token), body: { mode: "jlards" } }).then(({ body: joined }) => {
      const matchId = joined.matchId ?? "";
      expect(matchId, "the room's game").to.not.eq("");
      seatTwoJoins(matchId);
      cy.visitAs(one, routes.match(matchId), { onBeforeLoad: watchSockets });
    });
  });
  onSeatTwosTurn();
}

type Ranked = { ladder: string; record: { wins: number; losses: number } };

describe("74 Jlore Jlards online", () => {
  beforeEach(() => {
    cy.freeAccount(one);
    cy.freeAccount(two);
    cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
    setJlardsOpen(true);
  });

  afterEach(() => {
    cy.wsPlayer({ action: "reset" });
    cy.freeAccount(one);
    cy.freeAccount(two);
  });

  it("JJ12 a ranked game from the queue to its result, two turns of it queued", () => {
    cy.visitAs(one, "/jlards", { onBeforeLoad: watchSockets });
    // R2255000: no season record before the season's first ranked game.
    cy.get(ts(jlardsTestid.rank), { timeout: timeouts.view }).should("be.visible");
    cy.get(ts(jlardsTestid.record)).should("not.exist");
    cy.get(ts(jlardsTestid.queue)).should("not.be.disabled").click();
    cy.get(ts(jlardsTestid.queue)).should("be.disabled");
    enqueue(two, { mode: "jlards", seed: seedFor("74-jlards-ranked"), seat: "p2" });
    landedOn(MATCH_PATH, PAIRING_TIMEOUT_MS).then(seatTwoJoins);
    onSeatTwosTurn();

    runQueuedTurn(seatTwoEndsTurn);
    runQueuedTurn(seatTwoEndsTurn);

    seatTwoConcedes();
    cy.expectResult("Win");
    read<Ranked>(one, "/api/ranked?ladder=jlards").then((rank) => {
      expect(rank.ladder).to.eq("jlards");
      expect([rank.record.wins, rank.record.losses], "seat one's season").to.deep.eq([1, 0]);
    });
    read<Ranked>(two, "/api/ranked?ladder=jlards").then((rank) => {
      expect([rank.record.wins, rank.record.losses], "seat two's season").to.deep.eq([0, 1]);
    });
    cy.visitAs(one, "/jlards");
    cy.get(ts(jlardsTestid.record), { timeout: timeouts.view }).should("contain.text", "1–0–0");
  });

  it("JJ9 a connection lost with moves queued keeps them, and one back after the turn began runs them", () => {
    roomGame(seedFor("74-jlards-reconnect"));
    runQueuedTurn(() => {
      cy.then(() => wire.opened.length).then((had) => {
        dropConnection(false);
        expectReconnected(had);
      });
      expectQueuing(2);
      seatTwoEndsTurn();
    });
    runQueuedTurn(() => {
      dropConnection(true);
      cy.wrap(wire, { log: false, timeout: timeouts.view }).should(({ refused }) => {
        expect(refused, "the page tried to come back").to.be.greaterThan(0);
      });
      expectQueuing(2);
      seatTwoEndsTurn();
      cy.wsPlayer({ action: "awaitView", name: SEAT_TWO, where: { active: "p1" } });
      cy.then(() => {
        wire.down = false;
      });
    }, timeouts.settle);
  });

  it("JJ9 R79 a turn the server's clock ends starts the queue", () => {
    roomGame(seedFor("74-jlards-clock"));
    runQueuedTurn(() => undefined, (TURN_CLOCK_STEP_SECONDS[0] ?? 0) * MS_PER_SECOND + timeouts.settle);
  });
});
