// #5437: the lazily loaded tables install from one list, for the unit tests and for the component specs' support
// alike: the specs' support calls one function, and a unit test installs a table as it imports its reader (#9033).
// The component specs run only in the daily super run, so the support's shape is held here per pull request, as
// source text, beside the function's own behaviour.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { setSfxForTests, sfxNow } from "../audio/sfxLoader.ts";
import { clearSceneDataForTests, sceneDataReady } from "../cards/art/scene.ts";
import { cardTablesReady, resetCardTablesForTests } from "../cards/chinese.ts";
import { clearCosmeticOffersForTests, cosmeticOffersReady } from "../cards/versions.ts";
import { LAZY_TABLES } from "./lazyTableList.ts";
import { installLazyTablesForTests } from "./lazyTables.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

/** A file of the repository as code: the lines that are only a comment dropped. */
function read(fromRoot: string): string {
  return readFileSync(join(ROOT, fromRoot), "utf8")
    .split("\n")
    .filter((line) => !line.trimStart().startsWith("//"))
    .join("\n");
}

function emptyAllTables(): void {
  resetCardTablesForTests();
  clearSceneDataForTests();
  clearCosmeticOffersForTests();
  setSfxForTests(null);
}

// First in the file: nothing has emptied or installed a table yet, so only the import of each reader has.
describe("#9033 tables on import", () => {
  it("#9033 each table is ready in a file that imports its reader", () => {
    expect(sceneDataReady()).toBe(true);
    expect(cosmeticOffersReady()).toBe(true);
    expect(sfxNow()).not.toBeNull();
    expect(cardTablesReady()).toBe(true);
  });
});

describe("#5437 installLazyTablesForTests", () => {
  afterEach(async () => {
    await installLazyTablesForTests();
  });

  it("#5437 installs the Chinese tables, the scene tables, the cosmetic offers and the sound-effect recipes", async () => {
    emptyAllTables();
    expect([cardTablesReady(), sceneDataReady(), cosmeticOffersReady(), sfxNow()]).toEqual([false, false, false, null]);

    await installLazyTablesForTests();

    expect(cardTablesReady()).toBe(true);
    expect(sceneDataReady()).toBe(true);
    expect(cosmeticOffersReady()).toBe(true);
    expect(sfxNow()).not.toBeNull();
  });

  it("#5437 the scene tables, the offers and the recipes are in at once, the Chinese tables after their download", async () => {
    emptyAllTables();

    const done = installLazyTablesForTests();

    // The three synchronous tables land the moment the function is called: what the component support relies on if
    // the engine module's load is ever still in flight when a spec starts.
    expect(sceneDataReady()).toBe(true);
    expect(cosmeticOffersReady()).toBe(true);
    expect(sfxNow()).not.toBeNull();
    expect(cardTablesReady()).toBe(false);

    await done;
    expect(cardTablesReady()).toBe(true);
  });
});

describe("#5437 both kinds of test install the same tables", () => {
  const installs = LAZY_TABLES.map((table) => table.install);
  const installers = LAZY_TABLES.map((table) => table.installer).sort();

  it("#9033 the plugin and installLazyTablesForTests install the same tables", () => {
    const source = read("apps/web/src/test/lazyTables.ts");
    const imported = new Map(
      [...source.matchAll(/^import \{ install as (\w+) \} from "\.\/tables\/([\w-]+\.ts)";$/gm)].map(
        (match) => [match[2], match[1]],
      ),
    );
    expect([...imported.keys()].sort()).toEqual(installers);
    expect(readdirSync(join(ROOT, "apps/web/src/test/tables")).sort()).toEqual(installers);

    // The function's whole body is one call per entry of the list, so a table cannot be added to it alone.
    const body = /export async function installLazyTablesForTests\(\): Promise<void> \{\n([\s\S]*?)\n\}/.exec(source)?.[1];
    const calls = (body ?? "").split("\n").map((line) => line.trim().replace(/^await /, ""));
    expect(calls.filter((line) => line !== "").sort()).toEqual(
      LAZY_TABLES.map((table) => `${String(imported.get(table.installer))}(${table.install});`).sort(),
    );

    // An entry that named no reader or no function of it would leave the plugin doing nothing.
    for (const table of LAZY_TABLES) {
      expect(read(`apps/web/src/${table.reader}`), table.reader).toMatch(
        new RegExp(`^export function ${table.install}\\(`, "m"),
      );
    }
  });

  it("#9033 setup.ts installs no table: vitest.config.ts installs them on import, and the page's build does not", () => {
    const setup = read("apps/web/src/test/setup.ts");
    expect(setup).not.toContain("lazyTables");
    for (const name of [...installs, "loadSceneData"]) {
      expect(setup, `setup.ts calls ${name}`).not.toContain(`${name}(`);
    }
    expect(read("apps/web/vitest.config.ts")).toContain("lazyTablesOnImport()");
    expect(read("apps/web/vite.config.ts")).not.toContain("lazyTable");
  });

  it("#5437 the component support installs the lazy tables only through installLazyTablesForTests", () => {
    const support = read("e2e/support/component.tsx");
    expect(support).toMatch(/import \{ installLazyTablesForTests \} from "[^"]*lazyTables\.ts"/);
    for (const name of [...installs, "loadSceneData"]) {
      expect(support, `component.tsx calls ${name}`).not.toContain(`${name}(`);
    }
  });

  it("#5437 the component support awaits the engine module and the tables at its top level", () => {
    const support = read("e2e/support/component.tsx");
    expect(support).toMatch(/^await Promise\.all\(\[installLazyTablesForTests\(\), loadWasm\(\)\]\);$/m);
    expect(support).toContain("cy.wrap(loadWasm(), { timeout: 60_000 })");
  });

  it("#5437 lazyTables.ts imports nothing from node: or vitest", () => {
    expect(read("apps/web/src/test/lazyTables.ts")).not.toMatch(/from\s+["'](?:node:|vitest)/);
  });

  it("#5437 variant-ladders.cy.tsx leaves the cosmetic offers to the support file", () => {
    expect(read("e2e/cypress/component/variant-ladders.cy.tsx")).not.toContain("installCosmeticOffers");
  });
});
