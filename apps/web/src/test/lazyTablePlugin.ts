// #9033: unit tests install a lazy table when its reader is imported, not before every test file. The code is
// appended to the reader, so it runs after the reader's own body and hands its own functions to the installer:
// a test that mocks the reader is not asked for them. Once per test file, so a fresh copy after
// `vi.resetModules()` starts empty. Only `vitest.config.ts` uses it, never the page's build.

import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

import type { Plugin } from "vite";

import { LAZY_TABLES } from "./lazyTableList.ts";

const SRC = fileURLToPath(new URL("../", import.meta.url));

export function lazyTablesOnImport(): Plugin {
  return {
    name: "jackioh:lazy-tables-on-import",
    transform(code, id) {
      // The id whole, query and all: `chinese.ts?raw` is the file's text, not the reader.
      const path = relative(SRC, id).replaceAll("\\", "/");
      const table = LAZY_TABLES.find((entry) => entry.reader === path);
      if (table === undefined) return null;
      let installer = relative(dirname(path), `test/tables/${table.installer}`).replaceAll("\\", "/");
      if (!installer.startsWith(".")) installer = `./${installer}`;
      const appended = `
;{
  const installed = (globalThis.jackiohInstalledTables ??= new Set());
  if (!installed.has(${JSON.stringify(path)})) {
    installed.add(${JSON.stringify(path)});
    await (await import(${JSON.stringify(installer)})).install(${table.install});
  }
}
`;
      return { code: code + appended, map: null };
    },
  };
}
