// Spec 73's hands on a Battlegrounds puzzle (#9974, SPEC §18.15): the E2E server's hand-built one and its winning line,
// and that line played on the tavern by its clicks. Apart from puzzles.ts, whose specs do not play the mode.

import { apiUrl, type E2EAccount } from "./config.ts";
import { profileOf } from "./daily.ts";
import { realTimePasses } from "./noFixedWait.ts";
import { E2E_PUZZLES_PATH } from "./puzzles.ts";
import { ts } from "./testids.ts";
import { TUTORIAL_BOOT_TIMEOUT } from "./tutorial.ts";
import { bgTestid } from "../../apps/web/src/battlegrounds/testids.ts";
import { puzzlesTestid } from "../../apps/web/src/puzzles/testids.ts";
import type { BgAction } from "../../apps/web/src/wire/run.ts";
import { PUZZLE_MIN_MS_PER_ACTION } from "../../apps/web/src/wire/serverConfig.ts";

/** Stocks one Easy Battlegrounds puzzle no player has tried, the only one of its pool; yields its winning line by its id, with each of
 * the Hall of Fame's (R9975001). */
export function stockBgPuzzle(account: E2EAccount): Cypress.Chainable<Record<string, BgAction[]>> {
  return profileOf(account).then(({ id }) =>
    cy
      .request<{ lines: Record<string, BgAction[]> }>({
        method: "POST",
        url: apiUrl(E2E_PUZZLES_PATH),
        body: { profileId: id, battlegrounds: true },
      })
      .its("body.lines"),
  );
}

/** One move of a Battlegrounds puzzle by its clicks: a card bought, or played from the hand onto its lane. */
function performBg(action: BgAction): void {
  if (action.type === "buy") {
    cy.get(`${ts(bgTestid.tavern)} ${ts(bgTestid.card(action.uid))}`).click();
    cy.get(ts(bgTestid.buy)).click();
    cy.get(`${ts(bgTestid.tavern)} ${ts(bgTestid.card(action.uid))}`).should("not.exist");
  } else if (action.type === "play" && action.lane !== undefined) {
    cy.get(`${ts(bgTestid.hand)} ${ts(bgTestid.card(action.uid))}`).click();
    cy.get(ts(bgTestid.zone("units", action.lane))).click();
    cy.get(`${ts(bgTestid.zone("units", action.lane))} .bg-card`).should("exist");
  } else {
    throw new Error(`the stocked puzzle's line has a move this spec cannot play: ${action.type}`);
  }
}

/** Plays the winning line of the Battlegrounds puzzle on the table and submits it, no faster than the server counts (R8356001). */
export function solveBgPuzzle(lines: Record<string, BgAction[]>): void {
  cy.get(ts(bgTestid.shop), { timeout: TUTORIAL_BOOT_TIMEOUT }).should("be.visible");
  cy.get(ts(puzzlesTestid.board))
    .invoke("attr", "data-puzzle")
    .then((id = "") => {
      const line = lines[id];
      expect(line, `the winning line of ${id}`).to.not.eq(undefined);
      if (line === undefined) return;
      line.forEach(performBg);
      realTimePasses(line.length * PUZZLE_MIN_MS_PER_ACTION);
      cy.get(ts(puzzlesTestid.submit)).should("not.be.disabled").click();
    });
}
