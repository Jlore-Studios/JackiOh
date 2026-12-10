// BUILD M8: Cypress runs against apps/web in `E2E=1` mode (the hotseat route plus a test server
// with fixture accounts). Seventeen specs, every one seeded, no fixed waits.

import { resolve } from "node:path";

import react from "@vitejs/plugin-react";
import { defineConfig } from "cypress";
import { patchMeta } from "../apps/web/patch-meta.ts";
import { jackiohAliases } from "../apps/web/vite.config.ts";
import { pinChrome } from "./support/chrome-pin.ts";
import { registerTasks } from "./support/tasks/index.ts";

/**
 * E2E_WINDOW_SIZE=W,H launches the browser at that window size. Headless Chrome's default window crops a
 * `capture: "viewport"` shot taller than about 633 px, so a run that must show a whole 1280x720 or 390x844
 * screen (spec 25's `--expose shots=1`, the lobby component spec's device sizes) passes a larger one. Unset,
 * the browser launches exactly as before.
 */
function launchAtWindowSize(on: Cypress.PluginEvents): void {
  const windowSize = /^(\d+),(\d+)$/.exec(process.env.E2E_WINDOW_SIZE ?? "");
  if (windowSize === null) return;
  const [, width, height] = windowSize;
  on("before:browser:launch", (browser, launchOptions) => {
    if (browser.family === "chromium" && browser.name !== "electron") {
      launchOptions.args.push(`--window-size=${String(width)},${String(height)}`);
    } else if (browser.name === "electron") {
      launchOptions.preferences.width = Number(width);
      launchOptions.preferences.height = Number(height);
    }
    return launchOptions;
  });
}

export default defineConfig({
  // The layout BUILD §1 fixes: e2e/cypress/e2e/*.cy.ts, e2e/fixtures/decks/*.json, e2e/support/.
  e2e: {
    baseUrl: process.env.E2E_BASE_URL ?? "http://localhost:5173",
    specPattern: "cypress/e2e/**/*.cy.ts",
    supportFile: "support/e2e.ts",
    fixturesFolder: "fixtures",
    // E2E_ARTIFACTS moves the screenshots, videos and downloads (and E2E_KEEP_ASSETS=1 stops the
    // trash at the start of a run), so two runs on one machine never delete each other's evidence (e2e/README.md).
    screenshotsFolder: `${process.env.E2E_ARTIFACTS ?? "artifacts"}/screenshots`,
    videosFolder: `${process.env.E2E_ARTIFACTS ?? "artifacts"}/videos`,
    trashAssetsBeforeRuns: process.env.E2E_KEEP_ASSETS !== "1",
    downloadsFolder: `${process.env.E2E_ARTIFACTS ?? "artifacts"}/downloads`,
    video: false,
    screenshotOnRunFailure: true,
    // BUILD M5-T1 renders at 1280x720; the responsive case (390x844) is a component test there,
    // and specs that care set their own viewport with cy.viewport().
    viewportWidth: 1280,
    viewportHeight: 720,
    // Waits are assertions, so the command timeout is the only knob. Animations top out at 700 ms
    // (BUILD M5-T4 trapFired); a view push from the match actor is the slow case.
    defaultCommandTimeout: 8_000,
    requestTimeout: 10_000,
    responseTimeout: 20_000,
    // Seeded games are deterministic, so a retry only ever papers over a networked flake. Keep it
    // at one and treat a spec that needs the retry as a bug report.
    retries: { runMode: 1, openMode: 0 },
    testIsolation: true,
    // Cypress 16: spec-visible variables live in `expose` (Cypress.expose(key), wrapped by support/config.ts);
    // override with `--expose wsUrl=…`. `WS_PATH` is `/ws/match` (crates/server/src/actor/ws_server.rs).
    expose: {
      apiUrl: process.env.E2E_API_URL ?? "http://localhost:8787",
      wsUrl: process.env.E2E_WS_URL ?? "ws://localhost:8787/ws/match",
      // Spec 49: the dev dashboard's client (apps/admin), served apart from the player site.
      adminUrl: process.env.E2E_ADMIN_URL ?? "http://localhost:5174",
      // 99-online-smoke.cy.ts only. It drives the DEPLOYED stack with real accounts, so it is
      // skipped unless `online` is "true" and every value comes from the environment — nothing
      // here is committed, and CI (which sets none of them) runs the spec as a skip.
      online: process.env.E2E_ONLINE ?? "",
      supabaseUrl: process.env.E2E_SUPABASE_URL ?? "",
      supabaseKey: process.env.E2E_SUPABASE_KEY ?? "",
      serverUrl: process.env.E2E_SERVER_URL ?? "",
      testPassword: process.env.E2E_TEST_PASSWORD ?? "",
      player1: process.env.E2E_PLAYER1 ?? "",
      player2: process.env.E2E_PLAYER2 ?? "",
    },
    async setupNodeEvents(on, config) {
      registerTasks(on, config);
      // Chrome 155's network service dies under Cypress's DevTools interception and Chrome 158 fails every spec
      // at its start, so on CI `chrome` is Chrome for Testing 154 (support/chrome-pin.ts).
      config.browsers = await pinChrome(config.browsers, resolve(config.projectRoot, ".."));
      launchAtWindowSize(on);
      return config;
    },
  },

  // -------------------------------------------------------------------------------- component ---
  //
  // BUILD M5-T1's acceptance: a fixture `PlayerView` with 10 units, 10 backrow cards and a stacked pile renders
  // without layout overflow at 1280x720 and 390x844. The snapshot half is apps/web/src/game/Board.test.tsx; the
  // pixel half needs a layout engine, and no seeded hotseat game reaches a 10/10 board. So component testing mounts
  // apps/web/src/test/fixtures.ts's `fullBoardView()` in a browser at both viewports, with its own `specPattern`,
  // support file and index page; `cypress run` with no flag still runs only `cypress/e2e`.
  component: {
    devServer: {
      framework: "react",
      bundler: "vite",
      viteConfig: {
        // The plugins apps/web/vite.config.ts uses, so a spec compiles the client the way the
        // client is built rather than through a second, nearly-identical pipeline.
        plugins: [react(), patchMeta()],
        // ONE React in the page: `cypress/react` resolves react from e2e/node_modules and apps/web/src from
        // apps/web/node_modules, and two copies are two dispatchers ("Invalid hook call"). `dedupe` resolves both
        // ids from this root. The client's `@jackioh/*` specifiers resolve to its wire layer as its build does
        // (docs/v0.3.0/SURFACE.md §10.4).
        resolve: { dedupe: ["react", "react-dom"], alias: jackiohAliases },
        server: {
          // The specs import apps/web/src/**, outside this Vite root, and e2e/ is its own pnpm root
          // (e2e/pnpm-workspace.yaml), so the repo root ("..", against the Vite root) must be allowed by name.
          fs: { allow: [".."] },
          // Not 5173, the client's port: with a client preview already up, Chrome resolved `localhost` to ::1,
          // fetched the support module from the CLIENT and failed the spec ("Failed to fetch dynamically imported
          // module"). `strictPort` turns a future collision into a plain bind error.
          port: Number(process.env.E2E_COMPONENT_PORT ?? 5273),
          strictPort: true,
        },
      },
    },
    // `.cy.tsx`, and only under cypress/component: the e2e glob is `cypress/e2e/**/*.cy.ts` and
    // the two cannot collide.
    specPattern: "cypress/component/**/*.cy.tsx",
    supportFile: "support/component.tsx",
    indexHtmlFile: "support/component-index.html",
    // NOT the e2e run's `artifacts/screenshots`: Cypress trashes its screenshots folder at the
    // start of every run, so sharing one would mean a component run silently deleting the
    // evidence a red e2e run had just left behind.
    screenshotsFolder: `${process.env.E2E_ARTIFACTS ?? "artifacts"}/component/screenshots`,
    videosFolder: `${process.env.E2E_ARTIFACTS ?? "artifacts"}/component/videos`,
    trashAssetsBeforeRuns: process.env.E2E_KEEP_ASSETS !== "1",
    video: false,
    screenshotOnRunFailure: true,
    // BUILD M5-T1's first viewport, matching the e2e block above. Nothing measured depends on it:
    // the spec calls `cy.viewport()` for BOTH sizes explicitly rather than inheriting one of them,
    // so a change here cannot quietly move what was measured.
    viewportWidth: 1280,
    viewportHeight: 720,
    // A mounted fixture is deterministic — there is no server, no socket and no seed — so a retry
    // could only ever hide a real layout regression behind a second roll of the same dice.
    retries: { runMode: 0, openMode: 0 },
    // No `testIsolation` here: Cypress rejects the option outright for component testing, where a
    // test is isolated by construction — each one mounts a fresh `fullBoardView()` of its own.
    async setupNodeEvents(on, config) {
      // Same Chrome 155 network-service crash as the e2e block above: component specs fetch
      // Vite modules through the same DevTools interception, and Chrome 158 fails them at their start
      // the same way, so `chrome` is pinned the same way (support/chrome-pin.ts).
      config.browsers = await pinChrome(config.browsers, resolve(config.projectRoot, ".."));
      // #3730: the lobby's shots at #3728's device sizes are whole only in a window that holds them.
      launchAtWindowSize(on);
      on("task", {
        /**
         * Print a measured layout row in the terminal: Cypress swallows the browser's `console.log` and run mode
         * prints no `cy.log`, so this is how a measurement reaches the CI log.
         */
        "layout:report"(row: unknown) {
          console.log(`[M5-T1 layout] ${JSON.stringify(row)}`);
          return null;
        },
      });
      return config;
    },
  },
});
