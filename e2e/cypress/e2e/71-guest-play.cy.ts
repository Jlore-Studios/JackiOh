// 71: playing with no account (SPEC §9.4, §9.5; R10420000, R10420005). A visitor's browser goes from the Play page into
// a Casual game and through it, and from a friend's lobby link into a game against its host. Both pass Cloudflare's
// check with its published test keys (support/guest.ts). The other seat plays over HTTP and its own socket, as in 54.

import { guestTestid } from "../../../apps/web/src/auth/testids.ts";
import { lobbyTestid } from "../../../apps/web/src/lobby/testids.ts";
import { menuShellTestid } from "../../../apps/web/src/shell/testids.ts";
import { accounts, apiUrl, bearerHeaders, routes, server, timeouts, type E2EAccount } from "../../support/config.ts";
import { passGuestScreen } from "../../support/guest.ts";
import { PAIRING_TIMEOUT_MS, SEAT_TWO, enqueue, seatTwoConcedes } from "../../support/online.ts";
import { PLAY_CASUAL, PLAY_NOW, REMATCH_OFFER, heroId, ts } from "../../support/testids.ts";

const MATCH_PATH = /^\/match\/([^/]+)$/;
const PHONE = { width: 390, height: 844 } as const;
/** R10420006. */
const ACCOUNT_KEEPS = "match-account-keeps";

/** The visitor's board is up: `account` takes the other seat, gives the game up, and the visitor reads the result. */
function winAgainst(account: E2EAccount): void {
  cy.location("pathname", { timeout: PAIRING_TIMEOUT_MS }).should("match", MATCH_PATH);
  cy.get(ts(heroId("you")), { timeout: timeouts.view }).should("be.visible");
  cy.location("pathname").then((pathname) => {
    const matchId = MATCH_PATH.exec(pathname)?.[1] ?? "";
    cy.wsPlayer({ action: "connect", name: SEAT_TWO, url: server.ws(), token: account.token, matchId })
      .its("view")
      .should("be.an", "object");
    seatTwoConcedes();
  });
  cy.get(ts(REMATCH_OFFER), { timeout: timeouts.view }).should("be.visible");
}

describe("71 playing with no account", () => {
  afterEach(() => {
    cy.wsPlayer({ action: "disconnect", name: SEAT_TWO });
  });

  it("R10420005 the Play page, signed out: Play now, the one screen, and a Casual game to its end", () => {
    const opponent = accounts.p2();
    cy.freeAccount(opponent);
    cy.visit(routes.play());
    cy.get(ts(PLAY_CASUAL), { timeout: timeouts.view }).should("be.visible");
    cy.get(ts(PLAY_NOW)).click();
    passGuestScreen();
    cy.get(ts(menuShellTestid.queue), { timeout: timeouts.view }).should("be.visible");
    enqueue(opponent, { mode: "random", ranked: false });
    winAgainst(opponent);
    cy.get(ts(ACCOUNT_KEEPS)).should("be.visible");
  });

  it("R10420000 a friend's lobby link, signed out and at phone size: the one screen, the lobby and a game against its host", () => {
    const host = accounts.p1();
    cy.freeAccount(host);
    cy.viewport(PHONE.width, PHONE.height);
    const asHost = (path: string, body: object): Cypress.Chainable<Cypress.Response<{ code: string }>> =>
      cy.request<{ code: string }>({ method: "POST", url: apiUrl(path), headers: bearerHeaders(host.token), body });

    asHost("/api/lobbies", { format: "duel", mode: "random" }).then(({ body: { code } }) => {
      cy.visit(`/lobby/${code}`);
      cy.get(ts(guestTestid.screen), { timeout: timeouts.view }).then(([screen]) => {
        expect(screen?.ownerDocument.documentElement.scrollWidth, "nothing hangs off a phone's side").to.be.at.most(PHONE.width);
      });
      passGuestScreen();
      cy.get(ts(lobbyTestid.enter), { timeout: timeouts.view }).click();
      cy.get(ts(lobbyTestid.ready), { timeout: timeouts.view }).should("not.be.disabled").click();
      cy.get(`${ts(lobbyTestid.seat)}[data-seat="guest"]`, { timeout: timeouts.view }).should("have.attr", "data-state", "ready");
      asHost(`/api/lobbies/${code}/pick`, { mode: "random" });
      asHost(`/api/lobbies/${code}/ready`, { ready: true });
      asHost(`/api/lobbies/${code}/start`, {});
    });
    winAgainst(host);
    // R10420006: a lobby's game is no Casual one.
    cy.get(ts(ACCOUNT_KEEPS)).should("not.exist");
  });
});
