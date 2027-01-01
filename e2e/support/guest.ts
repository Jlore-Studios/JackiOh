// A visitor with no account in a spec (R10420001): the one screen, whose check is Cloudflare's own script with its
// published test keys, which the e2e server is started with (README.md, "Guest play"). They pass everyone.

import { consentTestid, guestTestid } from "../../apps/web/src/auth/testids.ts";
import { timeouts } from "./config.ts";
import { ts } from "./testids.ts";

/** Cloudflare's script, its widget and the server's question to Cloudflare, each over the network. */
const CHECK_TIMEOUT_MS = 30_000;

const BIRTH_YEAR = "1990";

/** Answers the screen and waits until it has let the visitor by. */
export function passGuestScreen(): void {
  cy.get(ts(guestTestid.screen), { timeout: timeouts.view }).should("be.visible");
  cy.get(ts(consentTestid.birthMonth)).select("1");
  cy.get(ts(consentTestid.birthYear)).select(BIRTH_YEAR);
  cy.get(ts(consentTestid.agree)).check();
  cy.get(`${ts(guestTestid.screen)}[data-check="passed"]`, { timeout: CHECK_TIMEOUT_MS }).should("exist");
  cy.get(ts(guestTestid.submit)).click();
  cy.get(ts(guestTestid.screen), { timeout: CHECK_TIMEOUT_MS }).should("not.exist");
}
