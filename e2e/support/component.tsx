// Component specs load the production global CSS for real layout. The support installs the engine module and
// what apps/web's test/setup.ts installs, through test/lazyTables.ts, so a new lazy table goes there once.

import { mount } from "cypress/react";

import "../../apps/web/src/index.css";
import { installLazyTablesForTests } from "../../apps/web/src/test/lazyTables.ts";
import { loadWasm } from "../../apps/web/src/wasm/index.ts";
// BUILD M8: a fixed cy.wait(ms) fails the spec that used it, here as in the e2e specs (#5403).
import "./noFixedWait.ts";

declare global {
  // eslint-disable-next-line @typescript-eslint/no-namespace -- the shape Cypress documents.
  namespace Cypress {
    interface Chainable {
      /** Mount a React element into `[data-cy-root]` (support/component-index.html). */
      mount: typeof mount;
    }
  }
}

Cypress.Commands.add("mount", mount);

// The await at the foot of this file is the load; a spec that loads the module itself waits on the same
// idempotent `loadWasm()` promise. This waits on it too, so a stalled download fails with a named timeout if a
// spec ever starts before the await has settled.
before(() => {
  cy.wrap(loadWasm(), { timeout: 60_000 });
});

// An uncaught error fails the spec: the default, made explicit as support/e2e.ts does.
Cypress.on("uncaught:exception", () => true);

// Cypress's Vite server imports this file before the spec, so the engine module (a card face is worked out in
// Rust and read through it, #3106) and every lazy table are in before the spec module is evaluated: a spec that
// reads one as it loads finds it there. The hooks above are registered without waiting on the download.
await Promise.all([installLazyTablesForTests(), loadWasm()]);
