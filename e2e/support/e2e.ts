// Loaded before every spec (cypress.config.ts -> supportFile).

import "./commands.ts";

// BUILD M8: a fixed cy.wait(ms) fails the spec that used it.
import "./noFixedWait.ts";

// Every TEST starts with no socket of its own and no match left running: `support/tasks/index.ts`
// resets the Node clients once per spec FILE, not once per attempt (`retries.runMode` is 1), so
// without this a retried networked spec opens against the match its first attempt left behind, and
// a `409 already_in_match` buries the real failure.
beforeEach(() => {
  cy.task("wsPlayer", { action: "reset" }, { log: false });
});

// An uncaught error in the client is a spec failure; nothing here swallows it (Cypress's default,
// made explicit for reviewers).
Cypress.on("uncaught:exception", () => true);
