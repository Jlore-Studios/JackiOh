// e2e/scripts/shard-specs.mjs: pull request e2e smoke spec selection (#5099).

import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const E2E = join(HERE, "../../../../e2e");
const SCRIPT = join(E2E, "scripts/shard-specs.mjs");

interface ReachedInfo {
  how: "names" | "deals" | "edited";
  cards: string[];
  decks?: string[];
}

interface Selection {
  specs: string[];
  added: string[];
  left: string[];
  load: number;
  budget: number;
  reached: Map<string, ReachedInfo>;
}

interface World {
  sources: Record<string, string>;
  decks: Record<string, string[]>;
  names: Record<string, string>;
  support?: Record<string, string>;
}

interface Script {
  SMOKE: string[];
  SMOKE_EXTRA_BUDGET_S: number;
  specWeight: (spec: string) => number;
  shardSpecs: (specs: string[], k: number, count: number, weight?: (spec: string) => number) => string[];
  smokeSpecs: (specs: string[]) => string[];
  smokeSelection: (every: string[], ids: string[], edited: string[], count: number, world: World, fixtures?: string[]) => Selection;
  fixtureSpecs: (fixtures: string[], specs: string[], world: World) => Map<string, string[]>;
  reachedSpecs: (ids: string[], specs: string[], world: World) => Map<string, ReachedInfo>;
  readWorld: (root: string, ids: string[]) => World;
}

describe("e2e-smoke-selection", () => {
  let script: Script;
  let every: string[];
  const stubDirs: string[] = [];

  beforeAll(async () => {
    script = (await import(pathToFileURL(SCRIPT).href)) as Script;
    every = readdirSync(join(E2E, "cypress/e2e")).filter((name) => name.endsWith(".cy.ts"));
  });

  afterEach(() => {
    for (const dir of stubDirs) {
      rmSync(dir, { recursive: true, force: true });
    }
    stubDirs.length = 0;
  });

  function makeStub(content: string): string {
    const dir = mkdtempSync(join(tmpdir(), "jackioh-stub-"));
    stubDirs.push(dir);
    const stubPath = join(dir, "jackioh");
    writeFileSync(stubPath, content, { mode: 0o755 });
    return stubPath;
  }

  function select(ids: string[], edited: string[] = [], count = 4, fixtures: string[] = []): Selection {
    return script.smokeSelection(every, ids, edited, count, script.readWorld(E2E, ids), fixtures);
  }

  it("#5099 with core-077 changed, selection includes 29 and 03 alongside SMOKE specs", () => {
    const res = select(["core-077"]);
    expect(res.specs).toContain("29-animated-trap.cy.ts");
    expect(res.specs).toContain("03-trap-opponent-turn.cy.ts");
    for (const smoke of script.smokeSpecs(every)) {
      expect(res.specs).toContain(smoke);
    }
  });

  it("#5099 with core-093 changed, selection includes 28-patch-011-ui.cy.ts", () => {
    const res = select(["core-093"]);
    expect(res.specs).toContain("28-patch-011-ui.cy.ts");
  });

  it("#5099 with no changed cards, selection is exactly SMOKE", () => {
    const res = select([]);
    expect(res.specs).toEqual(script.smokeSpecs(every));
    expect(res.added).toEqual([]);
    expect(res.left).toEqual([]);
  });

  it("#5099 with core-025 changed, respects budget, ranks names before deals, and reports left", () => {
    const res = select(["core-025"]);
    expect(res.load).toBeLessThanOrEqual(script.SMOKE_EXTRA_BUDGET_S * 4);
    const addedWeightSum = res.added.reduce((sum, spec) => sum + script.specWeight(spec), 0);
    expect(res.load).toBe(addedWeightSum);

    let seenDeals = false;
    for (const spec of res.added) {
      const how = res.reached.get(spec)?.how;
      if (how === "deals") {
        seenDeals = true;
      } else if (how === "names") {
        expect(seenDeals).toBe(false);
      }
    }

    expect(res.left.length).toBeGreaterThan(0);
    for (const spec of res.left) {
      expect(res.added).not.toContain(spec);
    }
  });

  it.each([1, 4, 8])("#5099 partitions specs into %i shards without duplicates", (count) => {
    for (const ids of [["core-077"], ["core-025"]]) {
      const res = select(ids, [], count);
      const partitioned: string[] = [];
      for (let k = 1; k <= count; k++) {
        partitioned.push(...script.shardSpecs(res.specs, k, count));
      }
      expect([...partitioned].sort()).toEqual([...res.specs].sort());
      expect(new Set(partitioned).size).toBe(partitioned.length);
    }
  });

  it("#5120 specs 46 and 47 are never added even when sources quote changed cards and decks", () => {
    const changedCard = "core-077";
    const deckId = "fixture-deck";
    const base = script.readWorld(E2E, [changedCard]);
    const world: World = {
      sources: {
        ...base.sources,
        "46-menus-fit-one-screen.cy.ts": `"${changedCard}" "${deckId}"`,
        "47-tap-areas.cy.ts": `"${deckId}"`,
        "29-animated-trap.cy.ts": `"${changedCard}"`,
      },
      decks: {
        ...base.decks,
        [deckId]: [changedCard],
      },
      names: base.names,
    };

    const candidateSpecs = ["46-menus-fit-one-screen.cy.ts", "47-tap-areas.cy.ts", "29-animated-trap.cy.ts"];
    const reached = script.reachedSpecs([changedCard], candidateSpecs, world);
    expect(reached.has("46-menus-fit-one-screen.cy.ts")).toBe(false);
    expect(reached.has("47-tap-areas.cy.ts")).toBe(false);
    expect(reached.has("29-animated-trap.cy.ts")).toBe(true);

    const res = script.smokeSelection(every, [changedCard], [], 4, world);
    expect(res.reached.has("46-menus-fit-one-screen.cy.ts")).toBe(false);
    expect(res.reached.has("47-tap-areas.cy.ts")).toBe(false);
    expect(res.added).not.toContain("46-menus-fit-one-screen.cy.ts");
    expect(res.added).not.toContain("47-tap-areas.cy.ts");
    expect(res.left).not.toContain("46-menus-fit-one-screen.cy.ts");
    expect(res.left).not.toContain("47-tap-areas.cy.ts");
    expect(res.specs).not.toContain("46-menus-fit-one-screen.cy.ts");
    expect(res.specs).not.toContain("47-tap-areas.cy.ts");

    expect(res.reached.has("29-animated-trap.cy.ts")).toBe(true);
    expect(res.added).toContain("29-animated-trap.cy.ts");
  });

  it("#5562 an edited daily-only spec joins SMOKE even with no changed cards", () => {
    const editedSpec = "27-account-tutorial-and-email-link.cy.ts";
    const res = select([], [editedSpec]);
    expect(res.reached.get(editedSpec)?.how).toBe("edited");
    expect(res.added).toContain(editedSpec);
    expect(res.specs).toContain(editedSpec);
    for (const smoke of script.smokeSpecs(every)) {
      expect(res.specs).toContain(smoke);
    }
  });

  it("#5562 edited specs rank before names before deals within the budget", () => {
    const smokeFiles = script.smokeSpecs(every);
    const editedSpec = "27-account-tutorial-and-email-link.cy.ts";
    const namesSpec = "33-almanac.cy.ts";
    const dealsSpec = "32-tribute-full-board.cy.ts";
    const mini = [...smokeFiles, editedSpec, namesSpec, dealsSpec];
    const changedCard = "core-077";
    const deckId = "fixture-deck";
    const base = script.readWorld(E2E, [changedCard]);
    const world: World = {
      sources: {
        ...base.sources,
        [editedSpec]: "nothing a card check quotes",
        [namesSpec]: `"${changedCard}"`,
        [dealsSpec]: `"${deckId}"`,
      },
      decks: {
        ...base.decks,
        [deckId]: [changedCard],
      },
      names: base.names,
    };
    const res = script.smokeSelection(mini, [changedCard], [editedSpec], 4, world);
    expect(res.reached.get(editedSpec)?.how).toBe("edited");
    expect(res.reached.get(namesSpec)?.how).toBe("names");
    expect(res.reached.get(dealsSpec)?.how).toBe("deals");
    expect(res.added).toEqual([editedSpec, namesSpec, dealsSpec]);
    expect(res.left).toEqual([]);
  });

  it("#5562 edited specs 46 and 47 never join", () => {
    const banned = ["46-menus-fit-one-screen.cy.ts", "47-tap-areas.cy.ts"];
    const res = select([], banned);
    for (const spec of banned) {
      expect(res.reached.has(spec)).toBe(false);
      expect(res.added).not.toContain(spec);
      expect(res.left).not.toContain(spec);
      expect(res.specs).not.toContain(spec);
    }
    expect(res.specs).toEqual(script.smokeSpecs(every));
  });

  it("#5562 an edited spec over the per-shard budget is left to the daily run", () => {
    const heavy = "08-turn-cap-draw.cy.ts";
    expect(script.specWeight(heavy)).toBeGreaterThan(script.SMOKE_EXTRA_BUDGET_S);
    const res = select([], [heavy]);
    expect(res.reached.get(heavy)?.how).toBe("edited");
    expect(res.added).not.toContain(heavy);
    expect(res.left).toContain(heavy);
    expect(res.specs).toEqual(script.smokeSpecs(every));
  });

  it("#5924 editing 08-reserves-a.json reaches spec 08 and leaves it to the daily run", () => {
    const res = select([], [], 4, ["08-reserves-a.json"]);
    expect(res.reached.get("08-turn-cap-draw.cy.ts")?.how).toBe("edited");
    expect(res.left).toContain("08-turn-cap-draw.cy.ts");
    expect(res.added).not.toContain("08-turn-cap-draw.cy.ts");
    expect(res.specs).toEqual(script.smokeSpecs(every));
  });

  it("#5924 editing 08-do-nothing-b.json selects the four quoting specs, not the spec its field names", () => {
    const res = select([], [], 4, ["08-do-nothing-b.json"]);
    for (const spec of ["17-card-showcase-and-hovers.cy.ts", "21-radiant-marks.cy.ts", "25-overflow-animations.cy.ts", "43-preview-counted.cy.ts"]) {
      expect(res.added).toContain(spec);
      expect(res.reached.get(spec)?.how).toBe("edited");
      expect(res.reached.get(spec)?.decks).toEqual(["08-do-nothing-b"]);
    }
    expect(res.reached.has("08-turn-cap-draw.cy.ts")).toBe(false);
  });

  it("#5924 a fixture no spec quotes selects nothing, and no fixtures select exactly SMOKE", () => {
    for (const fixtures of [["zz-unquoted.json"], []]) {
      const res = select([], [], 4, fixtures);
      expect(res.specs).toEqual(script.smokeSpecs(every));
      expect(res.added).toEqual([]);
      expect(res.left).toEqual([]);
    }
  });

  it("#5924 a fixture-reached spec outranks a names or deals match and 46/47 never join", () => {
    const mini = [...script.smokeSpecs(every), "33-almanac.cy.ts", "46-menus-fit-one-screen.cy.ts"];
    const base = script.readWorld(E2E, ["core-077"]);
    const world: World = {
      ...base,
      sources: { ...base.sources, "33-almanac.cy.ts": `"core-077" "zz-fixture-deck"`, "46-menus-fit-one-screen.cy.ts": `"zz-fixture-deck"` },
    };
    const res = script.smokeSelection(mini, ["core-077"], [], 4, world, ["zz-fixture-deck.json"]);
    expect(res.reached.get("33-almanac.cy.ts")?.how).toBe("edited");
    expect(res.reached.get("33-almanac.cy.ts")?.decks).toEqual(["zz-fixture-deck"]);
    expect(res.reached.has("46-menus-fit-one-screen.cy.ts")).toBe(false);
    expect(res.added).toEqual(["33-almanac.cy.ts"]);
  });

  it("#6151 editing 09-deckbuilder-b.json selects specs 09 and 18 by the path form", () => {
    const res = select([], [], 4, ["09-deckbuilder-b.json"]);
    expect(res.added).toContain("09-deckbuilder.cy.ts");
    expect(res.added).toContain("18-deck-workshop.cy.ts");
    expect(res.reached.get("09-deckbuilder.cy.ts")?.how).toBe("edited");
    expect(res.reached.get("09-deckbuilder.cy.ts")?.decks).toEqual(["09-deckbuilder-b"]);
  });

  it("#6151 editing 50-busy-a.json and 50-busy-b.json each select spec 50 through its support helper", () => {
    for (const key of ["50-busy-a", "50-busy-b"]) {
      const res = select([], [], 4, [`${key}.json`]);
      expect(res.added).toContain("50-busy-board-frames.cy.ts");
      expect(res.reached.get("50-busy-board-frames.cy.ts")?.decks).toEqual([key]);
    }
  });

  it("#6151 a support helper selects only its direct importers", () => {
    const mini = [...script.smokeSpecs(every), "33-almanac.cy.ts", "34-other.cy.ts", "35-third.cy.ts"];
    const world: World = {
      sources: {
        ...script.readWorld(E2E, []).sources,
        "33-almanac.cy.ts": `import { X } from "../../support/zz.ts";`,
        "34-other.cy.ts": `import { Y } from "../../support/yy";`,
        "35-third.cy.ts": `import { X } from "../../support/other.ts";`,
      },
      decks: {},
      names: {},
      support: {
        "zz.ts": `export const D = "zz-fixture-deck";`,
        "yy.ts": `import { D } from "./zz.ts";`,
        "other.ts": `export const Z = 1;`,
      },
    };
    expect(script.fixtureSpecs(["zz-fixture-deck.json"], mini, world)).toEqual(new Map([["33-almanac.cy.ts", ["zz-fixture-deck"]]]));
  });

  it("#6151 a path-form fixture name does not prefix-match", () => {
    const world: World = { sources: { "33-almanac.cy.ts": 'cy.fixture("decks/zz-a-long.json")' }, decks: {}, names: {} };
    expect(script.fixtureSpecs(["zz-a.json"], ["33-almanac.cy.ts"], world).size).toBe(0);
    expect(script.fixtureSpecs(["zz-a-long.json"], ["33-almanac.cy.ts"], world).size).toBe(1);
  });

  it("#5924 CLI with a fixtures list adds the quoting specs on every shard", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null,"specs":[],"fixtures":["08-do-nothing-b.json"]}'\n`);
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.stderr).toContain("smoke: + 17-card-showcase-and-hovers.cy.ts");
    expect(res1.stderr).toContain("fixture 08-do-nothing-b");
    const runs = [1, 2, 3, 4].map(run);
    for (const res of runs) expect(res.status).toBe(0);

    const all = runs.flatMap((res) => res.stdout.trim().split(","));
    const quoting = ["17-card-showcase-and-hovers.cy.ts", "21-radiant-marks.cy.ts", "25-overflow-animations.cy.ts", "43-preview-counted.cy.ts"];
    const smokeFiles = script.smokeSpecs(every);
    expect(all.sort()).toEqual([...smokeFiles, ...quoting].map((s) => `cypress/e2e/${s}`).sort());
  });

  it("#5562 CLI with specs but no ids still adds the edited spec on every shard", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null,"specs":["27-account-tutorial-and-email-link.cy.ts"]}'\n`);
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.status).toBe(0);
    expect(res1.stderr).toContain("smoke: + 27-account-tutorial-and-email-link.cy.ts");
    expect(res1.stderr).toContain("edited");

    const all = [1, 2, 3, 4].flatMap((k) => run(k).stdout.trim().split(","));
    const edited = "cypress/e2e/27-account-tutorial-and-email-link.cy.ts";
    expect(all.filter((s) => s === edited).length).toBe(1);
    const smokeFiles = script.smokeSpecs(every).map((s) => `cypress/e2e/${s}`);
    expect(all.sort()).toEqual([...smokeFiles, edited].sort());
  });

  it("#5562 CLI with an overweight edited spec stays SMOKE-only and names the daily run", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null,"specs":["08-turn-cap-draw.cy.ts"]}'\n`);
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.status).toBe(0);
    expect(res1.stderr).toContain("08-turn-cap-draw.cy.ts");
    expect(res1.stderr).toContain("daily run");
    expect(res1.stderr).toContain("e2e: all");

    const all = [1, 2, 3, 4].flatMap((k) => run(k).stdout.trim().split(","));
    const smokeFiles = script.smokeSpecs(every).map((s) => `cypress/e2e/${s}`);
    expect(all.sort()).toEqual(smokeFiles.sort());
  });

  it("#5099 CLI without binary prints SMOKE shard 1 and shards together are SMOKE", () => {
    const missingBin = join(tmpdir(), "nonexistent-jackioh-bin");
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: missingBin },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.status).toBe(0);
    expect(res1.stdout.trim()).toBe("cypress/e2e/01-hotseat-full-game.cy.ts");

    const all = [1, 2, 3, 4].flatMap((k) => run(k).stdout.trim().split(","));
    const smokeFiles = script.smokeSpecs(every).map((s) => `cypress/e2e/${s}`);
    expect(all.sort()).toEqual(smokeFiles.sort());
  });

  it("#5099 CLI with core-077 changed stub includes 29 and 03 and logs to stderr", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":["core-077"],"notes":[],"warning":null}'\n`);
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.status).toBe(0);
    expect(res1.stderr).toContain("core-077");
    expect(res1.stderr).toContain("smoke: + 29-animated-trap.cy.ts");

    const all = [1, 2, 3, 4].flatMap((k) => run(k).stdout.trim().split(","));
    expect(all).toContain("cypress/e2e/29-animated-trap.cy.ts");
    expect(all).toContain("cypress/e2e/03-trap-opponent-turn.cy.ts");
    for (const smoke of script.smokeSpecs(every)) {
      expect(all).toContain(`cypress/e2e/${smoke}`);
    }

    const expected = script
      .smokeSelection(every, ["core-077"], [], 4, script.readWorld(E2E, ["core-077"]))
      .specs.map((s) => `cypress/e2e/${s}`);
    expect(all.sort()).toEqual(expected.sort());
  });

  it("#5099 CLI with empty ids stub or failing stub stays SMOKE", () => {
    const emptyStub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null}'\n`);
    const failStub = makeStub(`#!/bin/sh\nexit 1\n`);
    const smokeFiles = script.smokeSpecs(every).map((s) => `cypress/e2e/${s}`);

    const runWith = (stub: string) => {
      const all = [1, 2, 3, 4].flatMap((k) => {
        const res = spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
          cwd: E2E,
          env: { ...process.env, JACKIOH_BIN: stub },
          encoding: "utf8",
        });
        expect(res.status).toBe(0);
        return res.stdout.trim().split(",");
      });
      expect(all.sort()).toEqual(smokeFiles.sort());
    };

    runWith(emptyStub);

    const failRun1 = spawnSync(process.execPath, [SCRIPT, "--smoke", "1", "4"], {
      cwd: E2E,
      env: { ...process.env, JACKIOH_BIN: failStub },
      encoding: "utf8",
    });
    expect(failRun1.status).toBe(0);
    expect(failRun1.stderr).toContain("the list stays SMOKE");
    runWith(failStub);
  });
});
