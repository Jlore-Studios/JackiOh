// R109: the API's refusals (429) in the running test, shared by the specs whose menus spend an account's 300
// requests a minute fastest, 46 and 47 (#7306, #7376). A test that met one fails naming it: through
// `expectNoRefusal` when its screen drew anyway, and in front of the timeout when the refused read drew an error in
// the screen's place, which once read only as a selector never found.

import { apiUrl } from "./config.ts";

/** R109's refusal (R192's `rate_limited`). */
const HTTP_TOO_MANY_REQUESTS = 429;

/**
 * The running test's refusals, as "METHOD path", which the spy only watches. A socket upgrade or a `cy.request`
 * counts against the minute too, but `cy.intercept` sees neither, nor a request a test's own handler answers first
 * (`asPending`, a faked series or replay list).
 */
let refused: string[] = [];

/** How every refusal message starts, so the `fail` handler does not name the refusals twice. */
const REFUSED = "R109 refused";

/** Start watching the API's answers for the test about to run (call it from a `beforeEach`). */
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

function refusalMessage(): string {
  return `${REFUSED} ${refused.join(", ")} with 429: the account's 300 requests a minute were spent, so spread this spec's screens over more accounts`;
}

/**
 * Fail the test if the API refused any of its requests. Call it at a test's end, never from an `afterEach`: a
 * failing `afterEach` makes Cypress skip the rest of the suite.
 */
export function expectNoRefusal(): void {
  cy.then(() => {
    expect(refused, refusalMessage()).to.deep.equal([]);
  });
}
