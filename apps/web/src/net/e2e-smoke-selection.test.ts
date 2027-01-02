// e2e/scripts/shard-specs.mjs: pull request e2e smoke spec selection (#5099).

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const E2E = join(HERE, "../../../../e2e");
const SCRIPT = join(E2E, "scripts/shard-specs.mjs");
const ROOT = join(E2E, "..");

interface ReachedInfo {
  how: "names" | "deals" | "edited" | "mapped" | "mode";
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

interface ComponentSelection {
  specs: string[];
  edited: string[];
  left: string[];
  load: number;
  budget: number;
}

interface World {
  sources: Record<string, string>;
  decks: Record<string, string[]>;
  names: Record<string, string>;
  support?: Record<string, string>;
}

interface Script {
  SMOKE: string[];
  newSpecs: (added: string[], dir: string, suffix: string) => string[];
  SMOKE_EXTRA_BUDGET_S: number;
  specWeight: (spec: string) => number;
  shardSpecs: (specs: string[], k: number, count: number, weight?: (spec: string) => number) => string[];
  smokeSpecs: (specs: string[]) => string[];
  smokeSelection: (
    every: string[],
    ids: string[],
    edited: string[],
    count: number,
    world: World,
    fixtures?: string[],
    mapped?: Map<string, string[]>,
    weight?: (spec: string) => number,
  ) => Selection;
  fixtureSpecs: (fixtures: string[], specs: string[], world: World) => Map<string, string[]>;
  COMPONENT_CHANGED_BUDGET_S: number;
  componentWeight: (spec: string) => number;
  mappedSpecs: (map: Record<string, string[]>, paths: string[]) => Map<string, string[]>;
  readSpecMap: (root: string) => SpecMap;
  componentSelection: (
    every: string[],
    paths: string[],
    mapped: Map<string, string[]>,
    sources?: Record<string, string>,
  ) => ComponentSelection;
  reachedSpecs: (ids: string[], specs: string[], world: World) => Map<string, ReachedInfo>;
  readWorld: (root: string, ids: string[]) => World;
}

interface SpecMap {
  e2e: Record<string, string[]>;
  component: Record<string, string[]>;
}

/** The paths a spec's imports name, as SPEC_MAP must list at least: an apps/web/src file's folder, an e2e/support file itself, that file's own imports followed. */
function importedPaths(file: string, seen = new Set<string>()): Set<string> {
  const out = new Set<string>();
  for (const [, spec] of readFileSync(file, "utf8").matchAll(/(?:from|import)\s*(?:\(\s*)?["']([^"']+)["']/g)) {
    if (spec === undefined || !spec.startsWith(".")) continue;
    const base = resolve(dirname(file), spec);
    const target = [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts")].find((c) => existsSync(c) && statSync(c).isFile());
    if (target === undefined) continue;
    const path = relative(ROOT, target).split("\\").join("/");
    if (path.startsWith("apps/web/src/")) out.add(`${dirname(path)}/`);
    else if (path.startsWith("e2e/support/")) {
      out.add(path);
      if (!seen.has(path)) {
        seen.add(path);
        for (const more of importedPaths(target, seen)) out.add(more);
      }
    }
  }
  return out;
}

// #6013 replays: what #5624 (the sfx chunk, the pack opening's stamp) and #4158 (the sound tables) changed.
const P5624 = [
  "apps/web/src/audio/sfx.test.ts",
  "apps/web/src/audio/sfx.ts",
  "apps/web/src/audio/types.ts",
  "apps/web/src/i18n/zh-CN.json",
  "apps/web/src/packs/PackOpening.test.tsx",
  "apps/web/src/packs/PackOpening.tsx",
  "apps/web/src/packs/packs.css",
  "apps/web/src/packs/packs.ts",
  "apps/web/src/routes/shop.test.tsx",
  "e2e/cypress/component/audio-recipes.cy.tsx",
  "e2e/cypress/component/pack-opening.cy.tsx",
  "spec/pending/5571.md",
  "spec/rulings/R5571000.md",
];

// #9226 replays: what #8265 (the stats page's tabs) and #8669 (a marked card's cost) changed. #8265's SPEC note,
// rulings and docs page are left out: no spec is mapped to them or names them, and a docs path spelled here has
// ci-scope.test.ts ask CI to run web for it.
const P8265 = [
  "apps/web/src/i18n/zh-CN.json",
  "apps/web/src/routes/stats.css",
  "apps/web/src/routes/stats.test.tsx",
  "apps/web/src/routes/stats.tsx",
  "apps/web/src/spacing.test.ts",
  "apps/web/src/stats/CreatedPanel.test.tsx",
  "apps/web/src/stats/CreatedPanel.tsx",
  "apps/web/src/stats/testids.ts",
  "apps/web/src/stats/traits.ts",
  "apps/web/src/test/touchTitles.registry.ts",
  "spec/pending/8229.md",
];
const P8669 = [
  "apps/web/src/cards/KeywordOrder.test.tsx",
  "apps/web/src/cards/cards.css",
  "apps/web/src/game/Card.tsx",
  "apps/web/src/game/FieldBadges.tsx",
  "apps/web/src/game/board.css",
  "apps/web/src/game/field-badges.test.tsx",
  "apps/web/src/game/position-switch.test.tsx",
  "crates/cards/patches/pending/a-marked-field-card-on-a-phone-keeps-showing-its-cost-in-its.json",
  "e2e/cypress/component/board-layout.cy.tsx",
  "e2e/cypress/component/card-faces.cy.tsx",
];
const BOARD = ["apps/web/src/game/Board.tsx"];

describe("e2e-smoke-selection", () => {
  let script: Script;
  let every: string[];
  const stubDirs: string[] = [];

  /** The heaviest spec an edit could add, so no test names one that a WEIGHTS refresh can bring under the budget. */
  let heavy: string;

  beforeAll(async () => {
    script = (await import(pathToFileURL(SCRIPT).href)) as Script;
    every = readdirSync(join(E2E, "cypress/e2e")).filter((name) => name.endsWith(".cy.ts"));
    const smoke = script.smokeSpecs(every);
    const [heaviest] = every
      .filter((name) => !smoke.includes(name) && !["46", "47"].includes(name.slice(0, 2)))
      .sort((a, b) => script.specWeight(b) - script.specWeight(a));
    if (heaviest === undefined || script.specWeight(heaviest) <= script.SMOKE_EXTRA_BUDGET_S) {
      throw new Error("no spec outweighs SMOKE_EXTRA_BUDGET_S, so the overweight rule has nothing to be tested on");
    }
    heavy = heaviest;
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

  it("#6013 the spec map holds every e2e and component spec once, and nothing else", () => {
    const raw = readFileSync(join(E2E, "scripts/spec-map.json"), "utf8");
    const map = script.readSpecMap(E2E);
    expect(Object.keys(map).sort()).toEqual(["component", "e2e"]);
    const component = readdirSync(join(E2E, "cypress/component")).filter((name) => name.endsWith(".cy.tsx"));
    expect(Object.keys(map.e2e).sort(), "add the new e2e spec to e2e/scripts/spec-map.json").toEqual([...every].sort());
    expect(Object.keys(map.component).sort(), "add the new component spec to e2e/scripts/spec-map.json").toEqual([...component].sort());
    for (const spec of [...every, ...component]) {
      expect(raw.split(`"${spec}"`).length - 1, `${spec} appears once`).toBe(1);
    }
  });

  it("#6013 every path the map lists exists, a folder ending in / and a file not", () => {
    const map = script.readSpecMap(E2E);
    for (const [spec, entries] of [...Object.entries(map.e2e), ...Object.entries(map.component)]) {
      for (const entry of entries) {
        expect(existsSync(join(ROOT, entry)), `${spec}: ${entry}`).toBe(true);
        expect(statSync(join(ROOT, entry)).isDirectory(), `${spec}: ${entry}`).toBe(entry.endsWith("/"));
      }
    }
  });

  it("#6013 each spec's list holds the folders and support files its imports name", () => {
    const map = script.readSpecMap(E2E);
    for (const [kind, dir] of [["e2e", "cypress/e2e"], ["component", "cypress/component"]] as const) {
      for (const [spec, entries] of Object.entries(map[kind])) {
        const missing = [...importedPaths(join(E2E, dir, spec))].filter((path) => !entries.includes(path));
        expect(missing, `add these to ${spec}'s list in e2e/scripts/spec-map.json`).toEqual([]);
      }
    }
  });

  it("#6013 a folder covers the files directly in it, not its subfolders; a file covers itself", () => {
    const map = { "a.cy.ts": ["apps/web/src/cards/"], "b.cy.ts": ["e2e/support/play.ts"], "c.cy.ts": ["apps/web/src/packs/"] };
    expect([...script.mappedSpecs(map, ["apps/web/src/cards/CardFace.tsx"]).keys()]).toEqual(["a.cy.ts"]);
    expect([...script.mappedSpecs(map, ["apps/web/src/cards/art/manifest.ts"]).keys()]).toEqual([]);
    expect([...script.mappedSpecs(map, ["e2e/support/play.ts", "e2e/support/hotseat.ts"]).entries()]).toEqual([["b.cy.ts", ["e2e/support/play.ts"]]]);
    expect([...script.mappedSpecs(map, ["crates/engine/src/reduce.rs"]).keys()]).toEqual([]);
  });

  it("#6013 replaying #5624 plays 45-economy-loop in the smoke run, mapped after edited and names", () => {
    const mapped = script.mappedSpecs(script.readSpecMap(E2E).e2e, P5624);
    expect(mapped.get("45-economy-loop.cy.ts")).toEqual(["apps/web/src/packs/"]);
    const res = script.smokeSelection(every, [], [], 4, script.readWorld(E2E, []), [], mapped);
    expect(res.added).toContain("45-economy-loop.cy.ts");
    expect(res.reached.get("45-economy-loop.cy.ts")?.how).toBe("mapped");
    expect(script.smokeSelection(every, [], [], 4, script.readWorld(E2E, [])).added).toEqual([]);

    const ranked = script.smokeSelection(every, ["core-025"], ["27-account-tutorial-and-email-link.cy.ts"], 4, script.readWorld(E2E, ["core-025"]), [], mapped);
    const rank = { edited: 0, names: 1, mode: 1, mapped: 2, deals: 3 } as const;
    const order = ranked.added.map((spec) => rank[ranked.reached.get(spec)?.how ?? "deals"]);
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(ranked.reached.get("27-account-tutorial-and-email-link.cy.ts")?.how).toBe("edited");
  });

  it("#9976 a change to a run mode's content plays that mode's spec, and no other", () => {
    const cases = [
      { path: "crates/run/src/assault.json", spec: "59-assault.cy.ts", entry: "crates/run/src/assault.json" },
      { path: "crates/run/src/assault/day.rs", spec: "59-assault.cy.ts", entry: "crates/run/src/assault/" },
      { path: "crates/run/src/puzzle/hall_of_fame.json", spec: "65-puzzles.cy.ts", entry: "crates/run/src/puzzle/" },
      { path: "crates/run/src/puzzle/lab/deal.rs", spec: "65-puzzles.cy.ts", entry: "crates/run/src/puzzle/lab/" },
      { path: "crates/run/src/battlegrounds/content/heroes.json", spec: "66-battlegrounds.cy.ts", entry: "crates/run/src/battlegrounds/content/" },
      { path: "crates/run/src/battlegrounds/content/units/beast.json", spec: "66-battlegrounds.cy.ts", entry: "crates/run/src/battlegrounds/content/units/" },
    ];
    const map = script.readSpecMap(E2E).e2e;
    const world = script.readWorld(E2E, []);
    for (const { path, spec, entry } of cases) {
      expect(existsSync(join(ROOT, path)), path).toBe(true);
      const mapped = script.mappedSpecs(map, [path]);
      expect([...mapped], path).toEqual([[spec, [entry]]]);
      const res = script.smokeSelection(every, [], [], 1, world, [], mapped);
      expect([...res.specs].sort(), path).toEqual([...script.smokeSpecs(every), spec].sort());
      expect(res.left, path).toEqual([]);
    }
  });

  it("#10386 a change to a run mode's engine plays that mode's specs, within the budget", () => {
    const battlegrounds = ["66-battlegrounds.cy.ts", "68-battlegrounds-online.cy.ts"];
    const map = script.readSpecMap(E2E).e2e;
    const world = script.readWorld(E2E, []);
    for (const path of [
      "crates/run/src/battlegrounds/lobby.rs",
      "crates/run/src/battlegrounds/offers.rs",
      "crates/run/src/battlegrounds/combat/shown.rs",
      "crates/run/src/battlegrounds/bot/glue.rs",
    ]) {
      expect(existsSync(join(ROOT, path)), path).toBe(true);
      const mapped = script.mappedSpecs(map, [path]);
      expect([...mapped.keys()].sort(), path).toEqual(battlegrounds);
      const res = script.smokeSelection(every, [], [], 4, world, [], mapped);
      for (const spec of battlegrounds) expect(res.added, `${path} -> ${spec}`).toContain(spec);
      expect(res.left, path).toEqual([]);
    }
    for (const path of ["crates/run/src/fight.rs", "crates/run/src/lib.rs", "crates/run/src/config.rs", "crates/run/src/invariants.rs"]) {
      expect(existsSync(join(ROOT, path)), path).toBe(true);
      const mapped = script.mappedSpecs(map, [path]);
      expect([...mapped], path).toEqual([["60-dungeon-run.cy.ts", [path]]]);
      const res = script.smokeSelection(every, [], [], 4, world, [], mapped);
      expect(res.added, path).toContain("60-dungeon-run.cy.ts");
      expect(res.left, path).toEqual([]);
    }
    // The exact-file entries keep assault.json selecting spec 59 alone (#9976).
    expect([...script.mappedSpecs(map, ["crates/run/src/assault.json"]).keys()]).toEqual(["59-assault.cy.ts"]);
    // An engine-only diff touching all three modes fits one shard's extra budget.
    const both = script.mappedSpecs(map, ["crates/run/src/battlegrounds/lobby.rs", "crates/run/src/fight.rs"]);
    const res = script.smokeSelection(every, [], [], 4, world, [], both);
    expect(res.load).toBeLessThanOrEqual(script.SMOKE_EXTRA_BUDGET_S);
    expect(res.left).toEqual([]);
  });

  it("#10339 a change to the animation runner alone plays spec 31", () => {
    const spec = "31-counter-opponent-turn.cy.ts";
    const map = script.readSpecMap(E2E).e2e;
    const world = script.readWorld(E2E, []);
    for (const path of ["apps/web/src/game/animations.ts", "apps/web/src/game/causes.ts"]) {
      const mapped = script.mappedSpecs(map, [path]);
      expect(mapped.get(spec), path).toEqual([path]);
      expect(script.smokeSelection(every, [], [], 4, world, [], mapped).added, path).toContain(spec);
    }
  });

  /** SMOKE and `specs`, with `core-077` changed; `sources` are the made-up specs' own, and `dealing-deck` holds the card. */
  function tiers(specs: string[], sources: Record<string, string>, mapped: string[], edited: string[] = [], count = 4): Selection {
    const world: World = { sources, decks: { "dealing-deck": ["core-077"] }, names: {} };
    const files = [...script.smokeSpecs(every), ...specs];
    return script.smokeSelection(files, ["core-077"], edited, count, world, [], new Map(mapped.map((spec) => [spec, ["apps/web/src/game/"]])));
  }

  it("#9461 a spec naming a changed card plays after an edited one and before a mapped one, then deals", () => {
    const [edited, named, listed, dealing] = ["99-edited.cy.ts", "98-named.cy.ts", "97-listed.cy.ts", "96-dealing.cy.ts"];
    const sources = { [edited]: "", [named]: `"core-077"`, [listed]: "", [dealing]: `"dealing-deck"` };
    const res = tiers([edited, named, listed, dealing], sources, [listed], [edited]);
    expect(res.added).toEqual([edited, named, listed, dealing]);
  });

  it("#9461 a spec that names a changed card and is mapped is reported as names, and one that deals it as mapped", () => {
    const [named, dealing] = ["98-named.cy.ts", "96-dealing.cy.ts"];
    const res = tiers([named, dealing], { [named]: `"core-077"`, [dealing]: `"dealing-deck"` }, [named, dealing]);
    expect(res.reached.get(named)).toEqual({ how: "names", cards: ["core-077"] });
    expect(res.reached.get(dealing)?.how).toBe("mapped");
  });

  it("#9461 a spec too heavy for what is left is left, and a lighter later one still joins", () => {
    const dealing = "96-dealing.cy.ts";
    const res = tiers([heavy, dealing], { [heavy]: `"core-077"`, [dealing]: `"dealing-deck"` }, [], [], 1);
    expect(res.left).toEqual([heavy]);
    expect(res.added).toEqual([dealing]);
  });

  it.each([1, 3, 4])("#9461 the load stays within the budget, and 46 and 47 never join, with every spec mapped (%i shards)", (count) => {
    const ids = ["core-025", "core-077"];
    const mapped = new Map(every.map((spec) => [spec, ["apps/web/src/game/"]]));
    const res = script.smokeSelection(every, ids, [], count, script.readWorld(E2E, ids), [], mapped);
    expect(res.load).toBeLessThanOrEqual(res.budget);
    expect(res.load).toBe(res.added.reduce((sum, spec) => sum + script.specWeight(spec), 0));
    for (const spec of [...res.added, ...res.left]) expect(["46", "47"]).not.toContain(spec.slice(0, 2));
  });

  it("#6013 replaying #5624 plays pack-opening and audio-recipes among the component specs, within the budget", () => {
    const component = readdirSync(join(E2E, "cypress/component")).filter((name) => name.endsWith(".cy.tsx"));
    const res = script.componentSelection(component, P5624, script.mappedSpecs(script.readSpecMap(E2E).component, P5624));
    expect(res.edited.sort()).toEqual(["audio-recipes.cy.tsx", "pack-opening.cy.tsx"]);
    expect(res.specs.slice(0, 2)).toEqual(res.edited.sort((a, b) => script.componentWeight(a) - script.componentWeight(b) || (a < b ? -1 : 1)));
    expect(res.load).toBeLessThanOrEqual(script.COMPONENT_CHANGED_BUDGET_S);
    expect(res.load).toBe(res.specs.reduce((sum, spec) => sum + script.componentWeight(spec), 0));
    expect(res.left).toEqual(expect.arrayContaining(["card-faces.cy.tsx", "card-faces-1.cy.tsx"]));
    expect(script.componentSelection(component, ["crates/engine/src/reduce.rs"], new Map()).specs).toEqual([]);
  });

  it("#6013 CLI --component-changed prints the selection from JACKIOH_CHANGED_PATHS, and nothing without it", () => {
    const run = (env: Record<string, string>) =>
      spawnSync(process.execPath, [SCRIPT, "--component-changed"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_CHANGED_PATHS: "", JACKIOH_SMOKE_DIFF: "", ...env },
        encoding: "utf8",
      });
    const res = run({ JACKIOH_CHANGED_PATHS: P5624.join("\n") });
    expect(res.status, res.stderr).toBe(0);
    const printed = res.stdout.split(",");
    expect(printed).toContain("cypress/component/pack-opening.cy.tsx");
    expect(printed).toContain("cypress/component/audio-recipes.cy.tsx");
    expect(run({}).stdout).toBe("");
  });

  /** The component specs `--component-changed` picks for `paths`, from the real tree, map and spec sources. */
  function components(paths: string[]) {
    const dir = join(E2E, "cypress/component");
    const all = readdirSync(dir).filter((name) => name.endsWith(".cy.tsx"));
    const mapped = script.mappedSpecs(script.readSpecMap(E2E).component, paths);
    const sources = Object.fromEntries(all.map((name) => [name, readFileSync(join(dir, name), "utf8")]));
    return { mapped, res: script.componentSelection(all, paths, mapped, sources) };
  }

  /** A `mapped` list holding each of `specs`. */
  const listing = (specs: string[]) => new Map(specs.map((spec) => [spec, ["apps/web/src/game/"]]));

  it("#9226 replaying #8265 plays stats-header", () => {
    expect(components(P8265).res.specs).toContain("stats-header.cy.tsx");
  });

  it("#9226 a change to Board.tsx alone plays board-layout", () => {
    expect(components(BOARD).res.specs).toContain("board-layout.cy.tsx");
  });

  it("#9226 replaying #8669 leaves both card-faces and both card-diorama specs and plays the specs after them", () => {
    const { res } = components(P8669);
    // #9918: each part of a split sweep stays over the budget on its own.
    const sweeps = ["card-faces.cy.tsx", "card-faces-1.cy.tsx", "card-diorama.cy.tsx", "card-diorama-1.cy.tsx"];
    expect(res.left).toEqual(expect.arrayContaining(sweeps));
    expect(res.specs[0]).toBe("board-layout.cy.tsx");
    expect(res.specs.length).toBeGreaterThan(1);
  });

  it("#9391 an edit to card-faces-board plays it, and card-faces is still left to the daily run", () => {
    const board = "e2e/cypress/component/card-faces-board.cy.tsx";
    expect(components([board]).res.specs[0]).toBe("card-faces-board.cy.tsx");

    const { res } = components([board, "e2e/cypress/component/card-faces.cy.tsx"]);
    expect(res.specs).toContain("card-faces-board.cy.tsx");
    expect(res.left).toContain("card-faces.cy.tsx");
    expect(res.budget).toBe(180);
  });

  it("#9226 a spec names a changed file by its path or bare name, not by another file of the same name", () => {
    // The two listed weights, 30 s or more, sort after the unlisted specs' within a group.
    const named = "board-layout.cy.tsx";
    const lure = "mobile-ux.cy.tsx";
    const light = ["a.cy.tsx", "b.cy.tsx"];
    const all = [lure, ...light, named];
    const cases = [
      { path: "apps/web/src/stats/testids.ts", name: `import { ts } from "../../../apps/web/src/stats/testids.ts";`, other: `import { ts } from "../../support/testids.ts";` },
      { path: "apps/web/src/game/Board.tsx", name: "// Measured against `Board.tsx`.", other: "// Measured against LeaderBoard.tsx." },
    ];
    for (const { path, name, other } of cases) {
      const res = script.componentSelection(all, [path], listing(all), { [named]: name, [lure]: other });
      expect(res.specs[0], path).toBe(named);
      expect(res.specs.slice(1, 3).sort(), path).toEqual(light);
      expect(res.specs[3], path).toBe(lure);
    }
  });

  it("#9226 the same paths in any order pick the same specs, and another change picks others", () => {
    const all = Array.from({ length: 40 }, (_, i) => `made-up-${i}.cy.tsx`);
    const paths = ["apps/web/src/game/a.ts", "apps/web/src/game/b.ts"];
    const picked = (changed: string[]) => script.componentSelection(all, changed, listing(all)).specs;
    expect(picked(paths).length).toBeLessThan(all.length);
    expect(picked([...paths].reverse())).toEqual(picked(paths));
    expect(picked(["apps/web/src/game/c.ts"]).sort()).not.toEqual(picked(paths).sort());
  });

  it("#9226 the load stays within the budget and edited specs come first", () => {
    for (const paths of [P5624, P8265, P8669, BOARD]) {
      const { mapped, res } = components(paths);
      expect(res.load).toBeLessThanOrEqual(script.COMPONENT_CHANGED_BUDGET_S);
      expect(res.load).toBe(res.specs.reduce((sum, spec) => sum + script.componentWeight(spec), 0));
      const order = [...res.specs, ...res.left];
      expect([...order].sort()).toEqual([...new Set([...res.edited, ...mapped.keys()])].sort());
      const editedPlayed = res.specs.filter((spec) => res.edited.includes(spec));
      expect(res.specs.slice(0, editedPlayed.length)).toEqual(editedPlayed);
    }
  });

  it("#9226 CLI --component-changed reads the specs' sources", () => {
    const res = spawnSync(process.execPath, [SCRIPT, "--component-changed"], {
      cwd: E2E,
      env: { ...process.env, JACKIOH_CHANGED_PATHS: BOARD.join("\n"), JACKIOH_SMOKE_DIFF: "" },
      encoding: "utf8",
    });
    expect(res.status, res.stderr).toBe(0);
    expect(res.stdout.split(",")).toContain("cypress/component/board-layout.cy.tsx");
  });

  const ADDED = [
    "e2e/cypress/e2e/99-b.cy.ts",
    "e2e/cypress/e2e/98-a.cy.ts",
    "e2e/cypress/e2e/sub/x.cy.ts",
    "e2e/cypress/e2e/notes.md",
    "e2e/cypress/component/new-panel.cy.tsx",
    "e2e/cypress/component/helper.tsx",
    "apps/web/src/a.cy.ts",
  ];

  it("#6014 the specs a pull request adds are the spec files directly in the two spec folders, by name", () => {
    expect(script.newSpecs(ADDED, "cypress/e2e", ".cy.ts")).toEqual(["98-a.cy.ts", "99-b.cy.ts"]);
    expect(script.newSpecs(ADDED, "cypress/component", ".cy.tsx")).toEqual(["new-panel.cy.tsx"]);
    expect(script.newSpecs(["apps/web/src/game/board.ts"], "cypress/e2e", ".cy.ts")).toEqual([]);
  });

  it("#6014 CLI --new and --component-new print the added specs from JACKIOH_ADDED_PATHS, and nothing for none", () => {
    const run = (mode: string, added: string, ...more: string[]) =>
      spawnSync(process.execPath, [SCRIPT, mode, ...more], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_SMOKE_DIFF: "", JACKIOH_ADDED_PATHS: added },
        encoding: "utf8",
      });
    const e2e = run("--new", ADDED.join("\n"));
    expect(e2e.status, e2e.stderr).toBe(0);
    expect(e2e.stdout).toBe("cypress/e2e/98-a.cy.ts,cypress/e2e/99-b.cy.ts");
    expect(run("--component-new", ADDED.join("\n")).stdout).toBe("cypress/component/new-panel.cy.tsx");
    // A changed path that is not added is not new: JACKIOH_CHANGED_PATHS is not read.
    const none = spawnSync(process.execPath, [SCRIPT, "--new"], {
      cwd: E2E,
      env: { ...process.env, JACKIOH_SMOKE_DIFF: "", JACKIOH_ADDED_PATHS: "", JACKIOH_CHANGED_PATHS: ADDED.join("\n") },
      encoding: "utf8",
    });
    expect([none.status, none.stdout]).toEqual([0, ""]);
    // No shard and count: every run plays all of them.
    expect(run("--new", "", "1", "3").status).toBe(2);
  });

  it("#6344 an unread pull request diff fails --component-changed, --new and --component-new, and --smoke reads it as no mapped specs", () => {
    const empty = mkdtempSync(join(tmpdir(), "jackioh-no-git-"));
    try {
      const { JACKIOH_CHANGED_PATHS: _paths, JACKIOH_ADDED_PATHS: _added, ...rest } = process.env;
      const run = (args: string[], env: Record<string, string>) =>
        spawnSync(process.execPath, [SCRIPT, ...args], { cwd: E2E, env: { ...rest, JACKIOH_SMOKE_DIFF: "1", ...env }, encoding: "utf8" });
      const unreadable = { GIT_DIR: empty };
      const changed = run(["--component-changed"], unreadable);
      expect([changed.status, changed.stdout]).toEqual([1, ""]);
      expect(changed.stderr).toContain("could not read which paths the pull request changes");
      for (const mode of ["--new", "--component-new"]) {
        const res = run([mode], unreadable);
        expect([mode, res.status, res.stdout]).toEqual([mode, 1, ""]);
        expect(res.stderr).toContain("could not read which specs the pull request adds");
      }
      const smoke = run(["--smoke", "1", "4"], { ...unreadable, JACKIOH_BIN: join(tmpdir(), "nonexistent-jackioh-bin") });
      expect(smoke.status, smoke.stderr).toBe(0);
    } finally {
      rmSync(empty, { recursive: true, force: true });
    }
  });

  it("#6344 a push, whose HEAD has one parent, still selects nothing and exits 0 with --component-changed", () => {
    const repo = mkdtempSync(join(tmpdir(), "jackioh-push-"));
    try {
      const git = (...args: string[]) => spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", ...args], { encoding: "utf8" });
      expect(git("init", "-q").status).toBe(0);
      expect(git("commit", "-q", "--allow-empty", "-m", "one").status).toBe(0);
      const { JACKIOH_CHANGED_PATHS: _paths, ...rest } = process.env;
      const res = spawnSync(process.execPath, [SCRIPT, "--component-changed"], {
        cwd: E2E,
        env: { ...rest, JACKIOH_SMOKE_DIFF: "1", GIT_DIR: join(repo, ".git") },
        encoding: "utf8",
      });
      expect([res.status, res.stdout]).toEqual([0, ""]);
    } finally {
      rmSync(repo, { recursive: true, force: true });
    }
  });

  it("#6013 CLI --smoke adds the mapped spec on exactly one shard with JACKIOH_CHANGED_PATHS", () => {
    const missingBin = join(tmpdir(), "nonexistent-jackioh-bin");
    const all = [1, 2, 3, 4].flatMap((k) => {
      const res = spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: missingBin, JACKIOH_CHANGED_PATHS: "apps/web/src/packs/packs.ts" },
        encoding: "utf8",
      });
      expect(res.status, res.stderr).toBe(0);
      return res.stdout.trim().split(",");
    });
    const smokeFiles = script.smokeSpecs(every).map((s) => `cypress/e2e/${s}`);
    expect(all.sort()).toEqual([...smokeFiles, "cypress/e2e/45-economy-loop.cy.ts"].sort());
  });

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

  it("#10196 spec 46's two files play every menu size once between them", () => {
    const files = every.filter((name) => name.startsWith("46-"));
    const parts = files.map((name) => {
      const calls = [...readFileSync(join(E2E, "cypress/e2e", name), "utf8").matchAll(/^menusFitOneScreen\((\d+)\);$/gm)];
      expect(calls, `${name} plays one part`).toHaveLength(1);
      return Number(calls[0]?.[1]);
    });
    const support = readFileSync(join(E2E, "support/menusFit.ts"), "utf8");
    const count = Number(/^const PARTS = (\d+);$/m.exec(support)?.[1]);
    expect(support, "the sizes are dealt by their place in MENU_SIZES").toContain("MENU_SIZES.filter((_, at) => at % PARTS === part)");
    expect(count, "PARTS").toBeGreaterThan(1);
    expect(parts.sort(), "each part has one file").toEqual(Array.from({ length: count }, (_, part) => part));
  });

  it("#10457 spec 36's three files play every card once between them", () => {
    const files = every.filter((name) => name.startsWith("36-"));
    const parts = files.map((name) => {
      const calls = [...readFileSync(join(E2E, "cypress/e2e", name), "utf8").matchAll(/^meditativePlayThrough\((\d+)\);$/gm)];
      expect(calls, `${name} plays one part`).toHaveLength(1);
      return Number(calls[0]?.[1]);
    });
    const support = readFileSync(join(E2E, "support/meditativePlayThrough.ts"), "utf8");
    const count = Number(/^const PARTS = (\d+);$/m.exec(support)?.[1]);
    expect(support, "the cards are dealt by their place in the set").toContain("set.filter((_, at) => at % PARTS === part)");
    expect(count, "PARTS").toBe(3);
    expect(parts.sort(), "each part has one file").toEqual([0, 1, 2]);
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
    const res = select([], [heavy]);
    expect(res.reached.get(heavy)?.how).toBe("edited");
    expect(res.added).not.toContain(heavy);
    expect(res.left).toContain(heavy);
    expect(res.specs).toEqual(script.smokeSpecs(every));
  });

  it("#5924 a fixture deck an overweight spec quotes reaches it and leaves it to the daily run", () => {
    const base = script.readWorld(E2E, []);
    const world: World = { ...base, sources: { ...base.sources, [heavy]: `${base.sources[heavy]}\n"zz-fixture-deck"` } };
    const res = script.smokeSelection(every, [], [], 4, world, ["zz-fixture-deck.json"]);
    expect(res.reached.get(heavy)?.how).toBe("edited");
    expect(res.reached.get(heavy)?.decks).toEqual(["zz-fixture-deck"]);
    expect(res.left).toContain(heavy);
    expect(res.added).not.toContain(heavy);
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
      // Spec 50's measured weight is past SMOKE_EXTRA_BUDGET_S, so it is selected but left to the daily run.
      expect([...res.added, ...res.left]).toContain("50-busy-board-frames.cy.ts");
      expect(res.reached.get("50-busy-board-frames.cy.ts")?.how).toBe("edited");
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

  it("#6424 a changed card of 09-deckbuilder-b reaches 09-deckbuilder.cy.ts as deals", () => {
    const world = script.readWorld(E2E, ["core-026"]);
    const reached = script.reachedSpecs(["core-026"], ["09-deckbuilder.cy.ts"], world);
    expect(reached.get("09-deckbuilder.cy.ts")?.how).toBe("deals");
    expect(reached.get("09-deckbuilder.cy.ts")?.cards).toEqual(["core-026"]);
  });

  it("#6424 a changed card of 50-busy-a reaches 50-busy-board-frames.cy.ts", () => {
    const plain = script.reachedSpecs(["classic-014"], ["50-busy-board-frames.cy.ts"], script.readWorld(E2E, ["classic-014"]));
    expect(plain.get("50-busy-board-frames.cy.ts")?.how).toBe("deals");
    const anchor = script.reachedSpecs(["stinkyscape-116"], ["50-busy-board-frames.cy.ts"], script.readWorld(E2E, ["stinkyscape-116"]));
    expect(anchor.get("50-busy-board-frames.cy.ts")?.how).toBe("names");
  });

  it("#6424 a spec reaching the deck only through a support file is reached, transitively not", () => {
    const world: World = {
      sources: {
        "33-almanac.cy.ts": `import { setup } from "../../support/direct.ts";`,
        "34-other.cy.ts": `import { setup } from "../../support/indirect.ts";`,
        "35-third.cy.ts": `import { setup } from "../../support/other.ts";`,
        "46-menus-fit-one-screen.cy.ts": `import { setup } from "../../support/direct.ts";`,
      },
      decks: { "zz-deck": ["core-077"] },
      names: {},
      support: {
        "direct.ts": `export const deck = "zz-deck";`,
        "indirect.ts": `import { deck } from "./direct.ts";`,
        "other.ts": `export const x = 1;`,
      },
    };
    const specs = ["33-almanac.cy.ts", "34-other.cy.ts", "35-third.cy.ts", "46-menus-fit-one-screen.cy.ts"];
    const reached = script.reachedSpecs(["core-077"], specs, world);
    expect(reached.get("33-almanac.cy.ts")?.how).toBe("deals");
    expect(reached.has("34-other.cy.ts")).toBe(false);
    expect(reached.has("35-third.cy.ts")).toBe(false);
    expect(reached.has("46-menus-fit-one-screen.cy.ts")).toBe(false);
  });

  it("#6424 a spec naming decks/<key>.json is reached as deals", () => {
    const world: World = {
      sources: { "33-almanac.cy.ts": `cy.fixture("decks/zz-deck.json")` },
      decks: { "zz-deck": ["core-077"] },
      names: {},
    };
    const reached = script.reachedSpecs(["core-077"], ["33-almanac.cy.ts"], world);
    expect(reached.get("33-almanac.cy.ts")?.how).toBe("deals");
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
    const stub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null,"specs":["${heavy}"]}'\n`);
    const run = (k: number) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub },
        encoding: "utf8",
      });

    const res1 = run(1);
    expect(res1.status).toBe(0);
    expect(res1.stderr).toContain(heavy);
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

  it("#7814 --smoke logs the changed-cards warning alongside extras", () => {
    const warning = "could not read the base abc: no such commit; only the pending patches' cards are played";
    const stub = makeStub(
      `#!/bin/sh\ncat <<'JSON'\n${JSON.stringify({ ids: ["core-077"], specs: [], fixtures: [], notes: [], warning })}\nJSON\n`,
    );
    const { JACKIOH_SMOKE_DIFF: _diff, ...rest } = process.env;
    const res = spawnSync(process.execPath, [SCRIPT, "--smoke", "1", "4"], {
      cwd: E2E,
      env: { ...rest, JACKIOH_BIN: stub },
      encoding: "utf8",
    });
    expect(res.status, res.stderr).toBe(0);
    expect(res.stderr).toContain("smoke: + 29-animated-trap.cy.ts");
    expect(res.stderr).toContain(`smoke: warning: ${warning}`);
  });

  it("#8423 a changed-cards answer whose specs is no array is blamed on specs", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":[],"notes":[],"warning":null,"specs":"27-account.cy.ts"}'\n`);
    const res = spawnSync(process.execPath, [SCRIPT, "--smoke", "1", "4"], {
      cwd: E2E,
      env: { ...process.env, JACKIOH_BIN: stub },
      encoding: "utf8",
    });
    expect(res.status, res.stderr).toBe(0);
    expect(res.stderr).toContain("changed-cards failed (specs is no array)");
    expect(res.stderr).not.toContain("no ids and notes");
  });

  const JLARDS_SPEC = "73-jlards-game.cy.ts";
  const [COPPER, SILVER] = ["jlorejlards-001", "jlorejlards-002"];

  /** `smokeSelection` over the real tree at 4 shards, with `mapped` and `weight` as given. */
  function jlards(ids: string[], edited: string[] = [], mapped = new Map<string, string[]>(), weight = script.specWeight): Selection {
    return script.smokeSelection(every, ids, edited, 4, script.readWorld(E2E, ids), [], mapped, weight);
  }

  it("#10820 CLI with a changed Jlards card other than Copper adds spec 73 on exactly one shard and logs how", () => {
    const stub = makeStub(`#!/bin/sh\necho '{"ids":["${SILVER}"],"notes":[],"warning":null}'\n`);
    const runs = [1, 2, 3, 4].map((k) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", String(k), "4"], {
        cwd: E2E,
        env: { ...process.env, JACKIOH_BIN: stub, JACKIOH_CHANGED_PATHS: "" },
        encoding: "utf8",
      }),
    );
    for (const res of runs) expect(res.status, res.stderr).toBe(0);
    expect(runs[0]?.stderr).toContain(`smoke: + ${JLARDS_SPEC}`);
    expect(runs[0]?.stderr).toContain(`mode ${SILVER}`);
    const all = runs.flatMap((res) => res.stdout.trim().split(","));
    expect(all.sort()).toEqual([...script.smokeSpecs(every), JLARDS_SPEC].map((s) => `cypress/e2e/${s}`).sort());
  });

  it("#10820 every changed Jlards id is listed, Copper among them", () => {
    const res = jlards([COPPER, SILVER]);
    expect(res.reached.get(JLARDS_SPEC)).toEqual({ how: "mode", cards: [COPPER, SILVER] });
    expect(res.added).toContain(JLARDS_SPEC);
  });

  it("#10820 duel ids alone never reach spec 73", () => {
    for (const ids of [["core-077"], ["core-025"], ["core-077", "core-025"]]) {
      const res = jlards(ids);
      expect(res.reached.has(JLARDS_SPEC), ids.join()).toBe(false);
      expect([...res.added, ...res.left], ids.join()).not.toContain(JLARDS_SPEC);
      expect([...res.reached.values()].map(({ how }) => how)).not.toContain("mode");
    }
  });

  it("#10820 an edited 73 stays edited, and a mapped one stays mode", () => {
    expect(jlards([SILVER], [JLARDS_SPEC]).reached.get(JLARDS_SPEC)?.how).toBe("edited");
    const mapped = script.mappedSpecs(script.readSpecMap(E2E).e2e, ["apps/web/src/jlards/Shop.tsx"]);
    expect(jlards([SILVER], [], mapped).reached.get(JLARDS_SPEC)?.how).toBe("mode");
    expect(jlards([], [], mapped).reached.get(JLARDS_SPEC)?.how).toBe("mapped");
  });

  it("#10820 a spec 73 heavier than one shard's budget is left to the daily run", () => {
    const at = (seconds: number) => (spec: string) => (spec === JLARDS_SPEC ? seconds : script.specWeight(spec));
    for (const id of [SILVER, COPPER]) {
      const over = jlards([id], [], new Map(), at(script.SMOKE_EXTRA_BUDGET_S + 1));
      expect(over.left, id).toContain(JLARDS_SPEC);
      expect(over.added, id).not.toContain(JLARDS_SPEC);
      expect(jlards([id], [], new Map(), at(script.SMOKE_EXTRA_BUDGET_S)).added, id).toContain(JLARDS_SPEC);
    }
  });

  it("#7814 --smoke fails when the binary exists but errors under JACKIOH_SMOKE_DIFF, and stays SMOKE without a binary", () => {
    const failStub = makeStub(`#!/bin/sh\nexit 1\n`);
    const rest = process.env;
    // An empty path list keeps the real checkout's diff (CI's merge ref) out of the selection.
    const run = (bin: string) =>
      spawnSync(process.execPath, [SCRIPT, "--smoke", "1", "4"], {
        cwd: E2E,
        env: { ...rest, JACKIOH_SMOKE_DIFF: "1", JACKIOH_BIN: bin, JACKIOH_CHANGED_PATHS: "" },
        encoding: "utf8",
      });
    const failed = run(failStub);
    expect([failed.status, failed.stdout]).toEqual([1, ""]);
    expect(failed.stderr).toContain("could not read which cards the pull request changes");
    const missing = run(join(tmpdir(), "nonexistent-jackioh-bin"));
    expect(missing.status, missing.stderr).toBe(0);
    expect(missing.stdout.trim()).toBe("cypress/e2e/01-hotseat-full-game.cy.ts");
  });
});
