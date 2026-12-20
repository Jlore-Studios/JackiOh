// BUILD M8's guard (support/noFixedWait.ts, #5403) refuses a fixed `cy.wait(ms)`. `wait` is a dual command, so the
// guard's `args` hold the subject first and the pause second; these cases keep it reading the second slot.
// This spec mounts nothing.

const M8_MESSAGE = "BUILD M8 forbids a fixed cy.wait(ms)";

describe("BUILD M8's fixed-wait guard", () => {
  it("a fixed cy.wait(ms) fails with the BUILD M8 message", () => {
    let caught: Error | undefined;
    cy.on("fail", (error: Error) => {
      // Swallow only the guard's own error; any other failure stays one.
      if (!error.message.includes(M8_MESSAGE)) throw error;
      caught = error;
    });
    // The one numeric wait in e2e/, on purpose: it is what the guard must refuse. Never a pattern to copy.
    cy.wait(1);
    // A failing wait stops the queue before this runs; a wait the guard let through reaches it and fails the test.
    cy.then(() => {
      expect(caught?.message, "the guard refused cy.wait(1)").to.contain(M8_MESSAGE);
    });
  });

  it("an alias wait after a numeric subject is not refused", () => {
    cy.intercept({ method: "GET", pathname: "/no-fixed-wait/ping" }, { body: { ok: true } }).as("ping");
    cy.window({ log: false }).then((win) => {
      void win.fetch("/no-fixed-wait/ping");
    });
    cy.wrap(3).wait("@ping").its("response.statusCode").should("eq", 200);
  });

  it("cy.wait(0), the event-loop yield cy.mount queues itself, is not refused", () => {
    cy.wait(0, { log: false });
  });
});
