// BUILD M8: "No fixed `cy.wait(ms)`; waits are on `data-animating` clearing or on testids."
// The rule is enforced, not just documented: a numeric wait fails the spec that used it. Both supports install it,
// the e2e specs' (support/e2e.ts) and the component specs' (support/component.tsx, #5403).
//
// `wait` is a dual command (`prevSubject: "optional"`), so `Commands.overwrite` hands the guard its subject before the
// caller's arguments: `cy.wait(500)` arrives as `[undefined, 500]`, and `cy.wrap(3).wait("@alias")` as `[3, "@alias"]`.
// The pause is the argument after the subject; the subject is never checked (no-fixed-wait.cy.tsx proves both).
// `wait(0)` is no pause: it is the event-loop yield `cy.mount` (`@cypress/react`) queues after every mount, so it passes.
const refuseFixedWait = (originalFn: (...args: unknown[]) => unknown, ...args: unknown[]): unknown => {
  const [, msOrAlias] = args;
  if (typeof msOrAlias === "number" && msOrAlias !== 0) {
    throw new Error(
      "BUILD M8 forbids a fixed cy.wait(ms). Wait on `data-animating` clearing (cy.settled()), on a testid, " +
        "or on the clock the code reads (cy.clock()/cy.tick(), or an assertion that it has moved) instead.",
    );
  }
  return originalFn(...args);
};

// `as never` only silences the overload gymnastics of Commands.overwrite; the guard itself is fully typed above.
Cypress.Commands.overwrite("wait", refuseFixedWait as never);

/** How much longer than `ms` `realTimePasses` retries before it fails: the slack of a busy CI runner. */
const REAL_TIME_SLACK_MS = 4_000;

/**
 * Yields once the page's real clock, `performance.now()` (what a drag's tilt and the document's animation
 * timeline read), has moved at least `ms` past the moment this is queued to run: an assertion on the time the code
 * reads, not a sleep. `cy.clock()` does not fake `performance`, so this moves under it too.
 */
export function realTimePasses(ms: number): Cypress.Chainable<number> {
  let from: number | undefined;
  return cy
    .window({ log: false })
    .then((win) => {
      from = win.performance.now();
    })
    .window({ log: false, timeout: ms + REAL_TIME_SLACK_MS })
    .should((win) => {
      expect(win.performance.now() - (from ?? Number.POSITIVE_INFINITY), `${ms} ms of real time`).to.be.at.least(ms);
    })
    .then((win) => win.performance.now());
}
