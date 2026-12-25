import { fileURLToPath } from "node:url";

import type { Alias } from "vite";

const REPO = fileURLToPath(new URL("../../", import.meta.url));
const WIRE = fileURLToPath(new URL("./src/wire/", import.meta.url));

/**
 * The `@jackioh/*` specifiers resolved to the client's wire layer (docs/v0.3.0/SURFACE.md §10.4). Exact matches only: `@jackioh/cards` and
 * `@jackioh/cards/catalog.json` are different modules. `vite.config.ts`, `vitest.config.ts` and the component tests' Vite server
 * (`e2e/cypress.config.ts`) use the same list; `tsconfig.json`'s `paths` state it again. In a file of its own, since `vitest run --changed` runs
 * every test when a file its config imports changes, and `vite.config.ts` imports much of the client (`static-pages.ts`, #8277).
 */
export const jackiohAliases: Alias[] = [
  { find: /^@jackioh\/shared$/, replacement: `${WIRE}index.ts` },
  { find: /^@jackioh\/engine\/config$/, replacement: `${WIRE}engineConfig.ts` },
  { find: /^@jackioh\/engine$/, replacement: `${WIRE}engine.ts` },
  { find: /^@jackioh\/validator$/, replacement: `${WIRE}validator.ts` },
  { find: /^@jackioh\/cards\/(catalog|flavour|chinese|chinese-terms)\.json$/, replacement: `${REPO}crates/cards/$1.json` },
  { find: /^@jackioh\/cards$/, replacement: `${WIRE}cards.ts` },
  { find: /^@jackioh\/ai(?:\/config)?$/, replacement: `${WIRE}ai.ts` },
  { find: /^@jackioh\/run$/, replacement: `${WIRE}run.ts` },
  { find: /^@jackioh\/server-config$/, replacement: `${WIRE}serverConfig.ts` },
];
