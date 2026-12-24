// #9027: the pictures a spec takes for a person to look at. No test reads them and CI keeps a passing run's
// nowhere, so they are taken only with `--expose shots=1` (e2e/README.md); a failing test still takes its own
// (`screenshotOnRunFailure`). A picture a test reads is `pixels.ts`'s `screenshot`, which is always taken.

/** Whether this run was asked for its pictures. A test that only takes pictures is registered behind it. */
export const SHOTS: boolean = ["1", "true"].includes(String(Cypress.expose("shots") ?? ""));

type ShotOptions = Partial<Cypress.Loggable & Cypress.Timeoutable & Cypress.ScreenshotOptions>;

/** Takes the picture `name` with `--expose shots=1`, of `selector`'s element when given; queues no command otherwise. */
export function evidenceShot(name: string, options?: ShotOptions, selector?: string): void {
  if (!SHOTS) return;
  if (selector === undefined) cy.screenshot(name, options);
  else cy.get(selector).screenshot(name, options);
}
