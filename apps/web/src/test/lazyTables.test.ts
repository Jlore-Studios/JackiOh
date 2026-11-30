// #5437: the lazily loaded tables install through one function, for the unit tests' setup and for the component
// specs' support alike. The component specs run only in the daily super run, so the support's shape is held here
// per pull request, as source text, beside the function's own behaviour.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { setSfxForTests, sfxNow } from "../audio/sfxLoader.ts";
import { clearSceneDataForTests, sceneDataReady } from "../cards/art/scene.ts";
import { cardTablesReady, resetCardTablesForTests } from "../cards/chinese.ts";
import { clearCosmeticOffersForTests, cosmeticOffersReady } from "../cards/versions.ts";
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

describe("#5437 the two setups share the one function", () => {
  const SETUPS = ["apps/web/src/test/setup.ts", "e2e/support/component.tsx"];
  const TABLE_INSTALLS = ["installSceneData", "installCosmeticOffers", "setSfxForTests", "loadCardTables", "loadSceneData"];

  it("#5437 setup.ts and the component support install the lazy tables only through installLazyTablesForTests", () => {
    for (const path of SETUPS) {
      const source = read(path);
      expect(source, path).toMatch(/import \{ installLazyTablesForTests \} from "[^"]*lazyTables\.ts"/);
      for (const name of TABLE_INSTALLS) {
        expect(source, `${path} calls ${name}`).not.toContain(`${name}(`);
      }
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
