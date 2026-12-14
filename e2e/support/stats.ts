// R3324000: what specs 46 and 47 share about /stats. The E2E server's newest patch has too few games, so its
// Cards tab says its data is still being collected and shows no figures and no filters; a spec that checks the
// page with its figures steps to the patch before, which shows them however few its games.

import { statsTestid } from "../../apps/web/src/stats/testids.ts";
import { timeouts, type E2EAccount } from "./config.ts";
import { ts } from "./testids.ts";

/**
 * Opens /stats and leaves it on a patch that shows its figures: the newest, or, while the newest is collecting,
 * the one before. `whileCollecting` runs on the collecting page first, when there is one.
 */
export function visitStatsFigures(whileCollecting?: () => void): void {
  cy.visit("/stats");
  cy.get(`${ts(statsTestid.cardsTable)}, ${ts(statsTestid.patchCollecting)}`, { timeout: timeouts.view }).should("be.visible");
  cy.get("body").then(($body) => {
    if ($body.find(ts(statsTestid.patchCollecting)).length === 0) return;
    whileCollecting?.();
    cy.get(ts(statsTestid.patchCollectingBack)).click();
  });
  cy.get(ts(statsTestid.cardsTable), { timeout: timeouts.view }).should("be.visible");
}

/**
 * R7324000: the Experimental tab and Advanced are a dev account's. Signs `account` in and answers its
 * `/api/auth/me` as the server does with `isDev` set, so the next visit to /stats is a dev account's.
 */
export function asStatsDev(account: E2EAccount): void {
  cy.intercept({ method: "GET", pathname: "/api/auth/me" }, (request) => {
    request.continue((response) => {
      if (response.statusCode === 200 && typeof response.body === "object" && response.body !== null) {
        response.body = { ...(response.body as Record<string, unknown>), isDev: true };
      }
    });
  });
  cy.signIn(account);
}
