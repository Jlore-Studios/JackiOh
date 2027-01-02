// 75: Jlore Jlards closed, as `JLARDS=off` leaves it (issue #10380; SPEC §19.8, R10375003, R10378000, R10380000).
// Networked (`E2E=1 cargo run --release -p jackioh-server`), the mode closed by `POST /api/e2e/jlards` for the test and
// opened again after it. Signed out and signed in, no screen offers the mode and its addresses are not found. Each
// absence is read beside something of the same list that is there, so a list not drawn yet passes nothing; and the same
// places with the mode open all show it, so a test id that moved fails here.
// `/jlards/practice` is left out: an e2e build serves it whatever the server says.

import { shellTestid } from "../../../apps/web/src/auth/testids.ts";
import { jlardsTestid } from "../../../apps/web/src/jlards/testids.ts";
import { lobbyTestid } from "../../../apps/web/src/lobby/testids.ts";
import { friendsTestid, togetherTestid } from "../../../apps/web/src/together/testids.ts";
import { accounts, apiUrl, bearerHeaders, routes, timeouts } from "../../support/config.ts";
import { makeFriends, profileOf } from "../../support/daily.ts";
import { setJlardsOpen } from "../../support/jlards.ts";
import { PLAY_BATTLEGROUNDS, playModeId, togetherChallengeModeId, ts } from "../../support/testids.ts";

const one = accounts.p1();
const two = accounts.p2();

type Session = "signed in" | "signed out";

function visit(session: Session, path: string): void {
  if (session === "signed in") cy.visitAs(one, path);
  else cy.visit(path);
}

/** `beside` is on the page, and `selector` with it only where the mode is open. */
function shows(open: boolean, beside: string, selector: string): void {
  cy.get(beside, { timeout: timeouts.view }).should("exist");
  cy.get(selector, { timeout: timeouts.view }).should(open ? "exist" : "not.exist");
}

/** The screens a visitor has too. */
function everyonesScreens(session: Session, open: boolean): void {
  visit(session, routes.play());
  shows(open, ts(PLAY_BATTLEGROUNDS), ts(playModeId("jlards")));

  cy.get("body").type("{ctrl}k");
  shows(open, ts("command-menu-entry-action-battlegrounds"), ts("command-menu-entry-action-jlards"));

  visit(session, "/almanac?game=jlards");
  shows(open, ts("game-tab-battlegrounds"), ts("game-tab-jlards"));

  for (const [path, there] of [
    ["/jlards", jlardsTestid.door],
    ["/jlards/how-to-play", jlardsTestid.rules],
  ] as const) {
    visit(session, path);
    cy.get(ts(open ? there : shellTestid.notFound), { timeout: timeouts.view }).should("be.visible");
    cy.get(ts(open ? shellTestid.notFound : there)).should("not.exist");
  }
}

/** The screens an account has: the ladder, its own ranks, a lobby's settings and a challenge. */
function accountScreens(open: boolean): void {
  cy.visitAs(one, "/leaderboard?ladder=jlards");
  cy.get(`${ts("leaderboard-ladder")} button`, { timeout: timeouts.view }).should(($buttons) => {
    const words = $buttons.toArray().map((button) => button.textContent ?? "");
    expect(words).to.include("All random");
    expect(words.includes("Jlore Jlards"), "the ladder switch offers the mode").to.eq(open);
  });

  cy.visitAs(one, "/account");
  shows(open, ts("account-random-rank"), ts("account-jlards-rank"));

  cy.request<{ code: string }>({ method: "POST", url: apiUrl("/api/lobbies"), headers: bearerHeaders(one.token), body: { format: "duel", mode: "random" } }).then(({ body }) => {
    cy.visitAs(one, `/lobby/${body.code}`);
    const settings = `select${ts(lobbyTestid.settings)}`;
    shows(open, `${settings} option[value="random"]`, `${settings} option[value="jlards"]`);
  });

  cy.request({ method: "POST", url: apiUrl("/api/presence"), headers: bearerHeaders(two.token) }).its("status").should("eq", 204);
  cy.visitAs(one, routes.replays());
  cy.get(ts(friendsTestid.button), { timeout: timeouts.view }).click();
  cy.get(`${ts(friendsTestid.panel)} ${ts(togetherTestid.challenge)}`, { timeout: timeouts.view }).first().click();
  shows(open, ts(togetherChallengeModeId("random")), ts(togetherChallengeModeId("jlards")));
}

describe("75 Jlore Jlards closed", () => {
  before(() => {
    profileOf(one).then((asker) => {
      profileOf(two).then((asked) => {
        makeFriends(one, two, asked.name, asker.id, asked.id);
      });
    });
  });

  afterEach(() => {
    setJlardsOpen(true);
    cy.freeAccount(one);
  });

  it("R10380000 a closed server: signed out, nothing offers the mode and its pages are not found", () => {
    setJlardsOpen(false);
    everyonesScreens("signed out", false);
  });

  it("R10380000 a closed server: signed in, nothing offers the mode and its pages are not found", () => {
    setJlardsOpen(false);
    everyonesScreens("signed in", false);
    accountScreens(false);
  });

  it("R10380000 opened again, the same places all show it", () => {
    setJlardsOpen(true);
    everyonesScreens("signed in", true);
    accountScreens(true);
  });
});
