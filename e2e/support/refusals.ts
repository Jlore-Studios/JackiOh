// R109's spy for the specs that open many signed-in screens a minute (46 and 47): the server refuses an account
// past 300 requests a minute (R192's `rate_limited`, a 429), and a refused read draws an error in a screen's place,
// which once read only as a selector never found (#7306, #7376). `watchRefusals` in a `beforeEach` and
// `expectNoRefusal` after each screen's checks make a refusal fail the test by name.

import { apiUrl } from "./config.ts";

/** R109's refusal (R192's `rate_limited`). */
const HTTP_TOO_MANY_REQUESTS = 429;

/** How every refusal message starts, so the `fail` handler does not name the refusals twice. */
const REFUSED = "R109 refused";

/**
 * The API's refusals in the running test, as "METHOD path", which the spy only watches. A socket upgrade or a
 * `cy.request` counts against the minute too, but `cy.intercept` sees neither, nor a request a test's own handler
 * answers first (`asPending`, a faked series).
 */
let refused: string[] = [];

function refusalMessage(): string {
  return `${REFUSED} ${refused.join(", ")} with 429: the account's 300 requests a minute were spent, so spread this spec's screens over more accounts`;
}

/**
 * Start watching the API's answers for the test about to run. A test that meets a refusal fails naming it: through
 * `expectNoRefusal` when its screen drew anyway, and in front of the timeout when the refused read drew an error.
 */
export function watchRefusals(): void {
  refused = [];
  cy.intercept({ url: apiUrl("/api/**") }, (req) => {
    req.on("response", (res) => {
      if (res.statusCode === HTTP_TOO_MANY_REQUESTS) refused.push(`${req.method} ${new URL(req.url).pathname}`);
    });
  });
  cy.on("fail", (error) => {
    if (refused.length > 0 && !error.message.startsWith(REFUSED)) error.message = `${refusalMessage()}\n\n${error.message}`;
    throw error;
  });
}

/** Fail the test if the API refused any of its requests. */
export function expectNoRefusal(): void {
  cy.then(() => {
    expect(refused, refusalMessage()).to.deep.equal([]);
  });
}
