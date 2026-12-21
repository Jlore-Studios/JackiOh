// What the specs that play online share (the queue, a room, a rematch, the economy loop): how long a pairing may take,
// the second seat's socket, the HTTP calls they all make as an account, and reading the hand the browser was dealt.
// Each was kept once per spec that needed it and is kept here instead (#8493).

import {
  MATCHMAKER_SWEEP_INTERVAL_SECONDS,
  RATING_WINDOW_FULL_AFTER_SECONDS,
  SERIES_MAX_GAMES,
  SERIES_PICK_SECONDS,
  SERIES_POLL_SECONDS,
  SERIES_WINS_NEEDED,
} from "../../apps/web/src/wire/serverConfig.ts";
import { cardId } from "./cards.ts";
import type { InstalledLoadout } from "./commands.ts";
import { apiUrl, bearerHeaders, constants, timeouts, type E2EAccount } from "./config.ts";
import { handCardId, ts, type QueueMode } from "./testids.ts";
import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";

export const MS_PER_SECOND = 1000;

/** Allow the §9.5/R108 window to reach MAX_FAIR_GAP (R640001), a sweep, poll, and render. */
export const PAIRING_TIMEOUT_MS =
  (RATING_WINDOW_FULL_AFTER_SECONDS + MATCHMAKER_SWEEP_INTERVAL_SECONDS + SERIES_POLL_SECONDS) *
    MS_PER_SECOND +
  timeouts.view;

/** The name the second seat's socket goes by (`cy.wsPlayer`). */
export const SEAT_TWO = "seat-two";

/** `POST /api/queue`'s answer. */
export type EnqueueBody = {
  ticketId: string;
  status: "open" | "matched" | "cancelled";
  matchId: string | null;
  seriesId: string | null;
  mode: QueueMode;
};

/** What a room's join answers with. */
export type JoinBody = {
  matchId: string | null;
  seriesId: string | null;
  code: string;
  seat: "p1" | "p2";
  mode: QueueMode;
};

/** `GET /api/auth/me`, as far as the queue specs read it: the match and the series an account is in. */
export type CurrentBody = { currentMatchId: string | null; currentSeriesId?: string | null };

export function currentOf(account: E2EAccount): Cypress.Chainable<CurrentBody> {
  return cy
    .request<CurrentBody>({ method: "GET", url: apiUrl("/api/auth/me"), headers: bearerHeaders(account.token) })
    .its("body");
}

export function enqueue(account: E2EAccount, body: Record<string, unknown>): Cypress.Chainable<Cypress.Response<EnqueueBody>> {
  return cy.request<EnqueueBody>({ method: "POST", url: apiUrl("/api/queue"), headers: bearerHeaders(account.token), body });
}

export function read<T extends object>(account: E2EAccount, path: string): Cypress.Chainable<T> {
  return cy
    .request<T>({ method: "GET", url: apiUrl(path), headers: bearerHeaders(account.token) })
    .then((response) => {
      expect(response.status, `GET ${path}`).to.eq(200);
    })
    .its("body");
}

/** Seat two concedes over its own socket (§2.5 stamps the socket's seat; `playerId` is only action-shape data). */
export function seatTwoConcedes(): void {
  cy.wsPlayer({ action: "send", name: SEAT_TWO, body: { type: "concede", playerId: "p2" } });
}

export function installed(value: InstalledLoadout | null): InstalledLoadout {
  expect(value, "cy.installLoadout has answered").to.not.eq(null);
  return value as InstalledLoadout;
}

export function deckOf(installed: InstalledLoadout | null): string {
  expect(installed, "cy.installLoadout has answered").to.not.eq(null);
  return installed?.deckIds[0] ?? "";
}

export const HAND_CARD = `[data-testid^="${handCardId("")}"]`;

export function browserHand(): Cypress.Chainable<string[]> {
  return cy
    .get(HAND_CARD, { timeout: timeouts.view })
    .should("have.length.at.least", constants.OPENING_DRAW[0])
    .then(($cards) => $cards.map((_index, element) => element.getAttribute("data-def-id") ?? "").get());
}

/**
 * A series between its games choosing among three decks, the clock running: the screen at its tallest
 * (`SeriesView`'s shape, apps/web/src/net/api.ts). `id` is its series; `now` is the server's clock (R333), here this browser's.
 */
export function seriesPicking(id: string, now: number): Record<string, unknown> {
  return {
    id,
    status: "picking",
    gameNo: 1,
    winsNeeded: SERIES_WINS_NEEDED,
    maxGames: SERIES_MAX_GAMES,
    pickDeadline: now + SERIES_PICK_SECONDS * MS_PER_SECOND,
    now,
    currentMatchId: null,
    ranked: true,
    you: {
      seat: "p1",
      wins: 0,
      trioName: "Main trio",
      decks: ["Aggro", "Control", "Ramp"].map((name, slot) => ({
        slot,
        name,
        cards: [cardId(slot + 1)],
        won: false,
        games: 0,
      })),
      pick: null,
      autoPick: false,
    },
    opponent: {
      wins: 0,
      decks: [0, 1, 2].map((slot) => ({ slot, won: false })),
      picked: false,
    },
    games: [],
    result: null,
  };
}

/** The turn is seat 1's again when the client re-enables its own `end-turn` (BUILD M5-T1). */
export function waitForMyTurn(): void {
  cy.get(ts(gameTestid.endTurn), { timeout: timeouts.view }).should("not.be.disabled");
}
