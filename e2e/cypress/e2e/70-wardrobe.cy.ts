// 70: the wardrobe (issue #10043; SPEC §14.2, R10043002), networked: seat one opens it from the Play hub, picks a hero and a
// profile picture there, and seat two's own browser shows both on the board of the game they then play.
//
// Every hero but Mr. Vanilla is earned, so seat one is the fixtures' dev account (R1310004): it is activated and
// granted every cosmetic (R3156001). The reseed at both ends makes it a new account again, with nothing owned or picked,
// so a retry and the next spec start clean. No wait depends on a clock.

import { E2E_RESEED_PATH, accounts, apiUrl, bearerHeaders, routes, seedFor, timeouts, type E2EAccount } from "../../support/config.ts";
import { PROFILE_FACE, heroId, ts, wardrobeStarId, wardrobeTabId, wardrobeTileId } from "../../support/testids.ts";
import { activate } from "../../support/turnstile.ts";

const SEED = seedFor("70-wardrobe");
const HERO = "gary";
const PICTURE = "picture-lotus";

/** Sends `body` as `account` and expects the server to take it. */
function send(account: E2EAccount, method: "POST" | "PUT", path: string, body: Cypress.RequestBody): void {
  cy.request({ method, url: apiUrl(path), headers: bearerHeaders(account.token), body }).its("status").should("eq", 200);
}

function reseed(): void {
  cy.request({ method: "POST", url: apiUrl(E2E_RESEED_PATH) }).its("status").should("eq", 200);
}

/** Asks the server until the account's favorite hero is `hero`: the save is debounced. */
function untilSaved(account: E2EAccount, hero: string, deadline: number): void {
  cy.request<{ settings: { groups: Record<string, { values: Record<string, string> } | undefined> } }>({
    method: "GET",
    url: apiUrl("/api/settings"),
    headers: bearerHeaders(account.token),
  }).then((response) => {
    if (response.body.settings.groups.cosmetics?.values.portrait === hero) return;
    expect(Date.now(), "the hero reached the account in time").to.be.lessThan(deadline);
    untilSaved(account, hero, deadline);
  });
}

describe("70 the wardrobe", () => {
  it("R10043002: a hero and a picture picked in the wardrobe are what the other player sees", () => {
    const one = accounts.econ();
    const two = accounts.p2();
    let matchId = "";
    cy.freeAccount(two);
    reseed();
    activate(one).its("body.status").should("eq", "active");
    send(one, "POST", "/api/dev/cosmetics", {});

    // The Play hub leads to the wardrobe's heroes; a star marks one.
    cy.visitAs(one, routes.play());
    cy.get(ts("play-wardrobe"), { timeout: timeouts.view }).click();
    cy.get(ts(wardrobeStarId(`portrait-${HERO}`)), { timeout: timeouts.view }).click();
    cy.get(ts(wardrobeStarId(`portrait-${HERO}`))).should("have.attr", "aria-pressed", "true");
    cy.get(ts("collection-wardrobe-preview-hero")).should("have.attr", "data-hero", HERO);

    // The picture is saved at the press, and the preview shows it once the server kept it.
    cy.get(ts(wardrobeTabId("profilePicture"))).click();
    cy.get(`${ts(wardrobeTileId(PICTURE))} button`).first().click();
    cy.get(`${ts("collection-wardrobe-preview")} ${ts(PROFILE_FACE)}`).should("have.attr", "data-picture", PICTURE);
    cy.then(() => {
      untilSaved(one, `portrait-${HERO}`, Date.now() + timeouts.view);
    });

    cy.request<{ code: string }>({
      method: "POST",
      url: apiUrl("/api/rooms"),
      headers: bearerHeaders(one.token),
      body: { mode: "random", seed: SEED, seat: "p1" },
    }).then((created) => {
      cy.request<{ matchId?: string }>({
        method: "POST",
        url: apiUrl(`/api/rooms/${created.body.code}/join`),
        headers: bearerHeaders(two.token),
        body: { mode: "random" },
      }).then((joined) => {
        matchId = joined.body.matchId ?? "";
        expect(matchId, "the match the room made").to.not.eq("");
      });
    });

    // Seat two's own browser.
    cy.then(() => {
      cy.visitAs(two, routes.match(matchId));
    });
    cy.get(`${ts(heroId("opponent"))} [data-portrait-art="${HERO}"]`, { timeout: timeouts.view }).should("exist");
    cy.get(`${ts(PROFILE_FACE)}[data-picture="${PICTURE}"]`, { timeout: timeouts.view }).should("exist");

    cy.then(() => {
      cy.concedeAs(two, matchId);
      reseed();
    });
  });
});
