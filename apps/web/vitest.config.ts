import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

import { jackiohAliases } from "./aliases.ts";
import { json5Tables } from "./json5-tables.ts";
import { patchMeta } from "./patch-meta.ts";
import { lazyTablesOnImport } from "./src/test/lazyTablePlugin.ts";

export default defineConfig({
  // #9033: each table the client loads after its first screen installs when a test file imports its reader.
  plugins: [react(), patchMeta(), json5Tables(), lazyTablesOnImport()],
  // The `@jackioh/*` specifiers resolve to the client's wire layer, as in the page's build (docs/v0.3.0/SURFACE.md §10.4).
  resolve: { alias: jackiohAliases },
  test: {
    name: "web",
    environment: "jsdom",
    globals: false,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
