// e2e/scripts/flake-hunt.mjs and refresh-weights.mjs (#6015): what a hunt counts as a pass, and how the super
// runs' logs become shard-specs.mjs's two tables.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const E2E = join(HERE, "../../../../e2e");

interface Outcome {
  passed: boolean;
  retried: boolean;
  failed: string[];
}

interface Hunt {
  RUNS: number;
  resolveSpec: (name: string, e2e: string[], component: string[]) => { path: string; component: boolean }[];
  outcomeOf: (status: number | null, output: string) => Outcome;
  summary: (spec: string, outcomes: Outcome[]) => string;
}

interface Sample {
  spec: string;
  seconds: number;
  failed: boolean;
}

interface RunInfo {
  id: string | number;
  createdAt?: string;
  created_at?: string;
}

interface Refresh {
  COMPONENT_LISTED_FROM_S: number;
  shardCount: (workflow: string, job: string) => number;
  limitsShards: (limits: string, name: string) => number;
  parseDuration: (text: string) => number | undefined;
  specDurations: (log: string) => Sample[];
  measure: (samples: Sample[]) => Map<string, number>;
  e2eEntries: (every: string[], measured: Map<string, number>) => [string, number][];
  componentEntries: (every: string[], measured: Map<string, number>) => [string, number][];
  renderTable: (name: string, entries: [string, number][]) => string;
  replaceTable: (source: string, name: string, table: string) => string;
  renderProvenance: (runInfos: RunInfo[], branch: string) => string;
  replaceProvenance: (source: string, name: string, provenance: string) => string;
  readProvenance: (source: string, name: string) => string;
  provenanceDrift: (source: string) => string | undefined;
  shardLoads: (
    every: string[],
    count: number,
    weight: (spec: string) => number,
    seconds: (spec: string) => number,
    overhead: number,
  ) => number[];
}

interface Shards {
  componentWeight: (spec: string) => number;
  specWeight: (spec: string) => number;
}

/** One spec's "(Results)" box as a job's log holds it: GitHub's timestamp, Cypress's colours and its frame. */
function resultsBox(spec: string, duration: string, failing: number): string {
  const row = (label: string, value: string): string =>
    `2026-12-08T15:50:00.0000000Z \u001b[90m  │\u001b[39m \u001b[90m${label}:\u001b[39m        \u001b[32m${value}\u001b[39m      \u001b[90m│\u001b[39m`;
  return [
    row("Tests", "3"),
    row("Passing", String(3 - failing)),
    row("Failing", String(failing)),
    row("Duration", duration),
    row("Spec Ran", spec),
  ].join("\n");
}

describe("#6015 flake-hunt.mjs: one spec run N times, and its pass rate", () => {
  let hunt: Hunt;
  let e2e: string[];
  let component: string[];

  beforeAll(async () => {
    hunt = (await import(pathToFileURL(join(E2E, "scripts/flake-hunt.mjs")).href)) as Hunt;
    e2e = readdirSync(join(E2E, "cypress/e2e")).filter((name) => name.endsWith(".cy.ts"));
    component = readdirSync(join(E2E, "cypress/component")).filter((name) => name.endsWith(".cy.tsx"));
  });

  it("runs a spec fifty times unless told otherwise, the count #6015's acceptance asks", () => {
    expect(hunt.RUNS).toBe(50);
  });

  it("finds a spec by its number, its file name or its path, and a component spec runs as one", () => {
    const lobby = [{ path: "cypress/e2e/54-private-lobby.cy.ts", component: false }];
    expect(hunt.resolveSpec("54", e2e, component)).toEqual(lobby);
    expect(hunt.resolveSpec("54-private-lobby.cy.ts", e2e, component)).toEqual(lobby);
    expect(hunt.resolveSpec("cypress/e2e/54-private-lobby.cy.ts", e2e, component)).toEqual(lobby);
    expect(hunt.resolveSpec("deckbuilder-layout.cy.tsx", e2e, component)).toEqual([
      {
        path: "cypress/component/deckbuilder-layout.cy.tsx",
        component: true,
      },
    ]);
  });

  it("a number two specs share resolves to both, in order, and a name that is no spec throws", () => {
    // 56-board-notices-overlay and 56-play-hub.
    expect(e2e.filter((spec) => spec.startsWith("56-")).length).toBeGreaterThan(1);
    expect(hunt.resolveSpec("56", e2e, component)).toEqual([
      { path: "cypress/e2e/56-board-notices-overlay.cy.ts", component: false },
      { path: "cypress/e2e/56-play-hub.cy.ts", component: false },
    ]);
    expect(() => hunt.resolveSpec("no-such-spec.cy.ts", e2e, component)).toThrow(/names 0 specs/);
  });

  it("a run whose test passed only on its second attempt is a failed run, though Cypress exits 0", () => {
    const retried = [
      "  54 private lobby — a 1v1 lobby from Create to the board",
      "    \u001b[33m(Attempt 1 of 2)\u001b[0m R3730002 a 1v1 lobby from Create to both players on the board",
      "    ✓ R3730002 a 1v1 lobby from Create to both players on the board (9000ms)",
    ].join("\n");
    expect(hunt.outcomeOf(0, retried)).toEqual({
      passed: false,
      retried: true,
      failed: ["R3730002 a 1v1 lobby from Create to both players on the board"],
    });
    expect(hunt.outcomeOf(0, "    ✓ R3730002 a 1v1 lobby from Create to both players on the board (9000ms)")).toEqual({
      passed: true,
      retried: false,
      failed: [],
    });
  });

  it("a failed run names the tests Mocha listed, once each, and not the suite its summary repeats", () => {
    const failed = [
      "    (Attempt 1 of 2) R3730002 a 1v1 lobby from Create to both players on the board",
      "    1) R3730002 a 1v1 lobby from Create to both players on the board",
      "  0 passing (26s)",
      "  1 failing",
      "  1) 54 private lobby — a 1v1 lobby from Create to the board",
      "       R3730002 a 1v1 lobby from Create to both players on the board:",
    ].join("\n");
    expect(hunt.outcomeOf(1, failed)).toEqual({
      passed: false,
      retried: true,
      failed: ["R3730002 a 1v1 lobby from Create to both players on the board"],
    });
    // A run Cypress could not start (no browser, no client) failed too, with no test to name.
    expect(hunt.outcomeOf(null, "")).toEqual({ passed: false, retried: false, failed: [] });
  });

  it("the summary is the pass rate and, for each failing test, the runs it failed in", () => {
    const pass: Outcome = { passed: true, retried: false, failed: [] };
    const fail: Outcome = { passed: false, retried: true, failed: ["R3730002 a lobby"] };
    const unnamed: Outcome = { passed: false, retried: false, failed: [] };
    expect(hunt.summary("cypress/e2e/54-private-lobby.cy.ts", Array.from({ length: 50 }, () => pass))).toBe(
      "cypress/e2e/54-private-lobby.cy.ts: 50 of 50 runs passed (100%)",
    );
    expect(hunt.summary("cypress/e2e/54-private-lobby.cy.ts", [pass, fail, pass, fail, unnamed]).split("\n")).toEqual([
      "cypress/e2e/54-private-lobby.cy.ts: 2 of 5 runs passed (40%)",
      "  failed in run 2, 4: R3730002 a lobby",
      "  failed in run 5: (no failing test was named: see the run's cypress.log)",
    ]);
  });
});

describe("#6015 refresh-weights.mjs: the shard tables from the super runs' logs", () => {
  let refresh: Refresh;
  let shards: Shards;

  beforeAll(async () => {
    refresh = (await import(pathToFileURL(join(E2E, "scripts/refresh-weights.mjs")).href)) as Refresh;
    shards = (await import(pathToFileURL(join(E2E, "scripts/shard-specs.mjs")).href)) as Shards;
  });

  it("reads Cypress's durations in seconds", () => {
    expect(refresh.parseDuration("25 seconds")).toBe(25);
    expect(refresh.parseDuration("1 minute, 9 seconds")).toBe(69);
    expect(refresh.parseDuration("3 minutes, 35 seconds")).toBe(215);
    expect(refresh.parseDuration("1 hour, 2 minutes, 3 seconds")).toBe(3723);
    expect(refresh.parseDuration("385ms")).toBe(0.385);
    expect(refresh.parseDuration("a while")).toBeUndefined();
  });

  it("takes one sample from each (Results) box of a job's log, with whether the spec failed", () => {
    const log = [
      resultsBox("54-private-lobby.cy.ts", "25 seconds", 1),
      "2026-12-08T15:50:01.0000000Z   Running:  02-prompts.cy.ts   (2 of 2)",
      resultsBox("02-prompts.cy.ts", "2 minutes, 30 seconds", 0),
      // The job was cancelled inside its next spec: no box, no sample.
      "2026-12-08T15:50:02.0000000Z   Running:  card-faces.cy.tsx   (3 of 3)",
    ].join("\n");
    expect(refresh.specDurations(log)).toEqual([
      { spec: "54-private-lobby.cy.ts", seconds: 25, failed: true },
      { spec: "02-prompts.cy.ts", seconds: 150, failed: false },
    ]);
  });

  it("a spec's weight is the median of the runs it passed in, in whole seconds, and of all of them when it never passed", () => {
    const measured = refresh.measure([
      { spec: "a.cy.ts", seconds: 10, failed: false },
      { spec: "a.cy.ts", seconds: 90, failed: true },
      { spec: "a.cy.ts", seconds: 12.2, failed: false },
      { spec: "a.cy.ts", seconds: 30, failed: false },
      { spec: "b.cy.ts", seconds: 40, failed: true },
      { spec: "b.cy.ts", seconds: 45, failed: true },
      { spec: "c.cy.ts", seconds: 0.2, failed: false },
    ]);
    expect([...measured]).toEqual([
      ["a.cy.ts", 13],
      ["b.cy.ts", 43],
      ["c.cy.ts", 1],
    ]);
  });

  it("WEIGHTS is keyed by a spec's two digits, the slower of two that share them, and an unmeasured spec keeps its weight", () => {
    const every = ["56-play-hub.cy.ts", "02-prompts.cy.ts", "56-board-notices-overlay.cy.ts", "08-turn-cap-draw.cy.ts"];
    const measured = new Map([
      ["02-prompts.cy.ts", 149],
      ["56-play-hub.cy.ts", 12],
      ["56-board-notices-overlay.cy.ts", 40],
    ]);
    expect(refresh.e2eEntries(every, measured)).toEqual([
      ["02", 149],
      ["08", shards.specWeight("08-turn-cap-draw.cy.ts")],
      ["56", 40],
    ]);
  });

  it("COMPONENT_WEIGHTS lists a spec from COMPONENT_LISTED_FROM_S, by file name", () => {
    const every = ["card-faces.cy.tsx", "oauth-row.cy.tsx", "board-layout.cy.tsx", "card-diorama.cy.tsx"];
    const measured = new Map([
      ["card-faces.cy.tsx", 721],
      ["oauth-row.cy.tsx", refresh.COMPONENT_LISTED_FROM_S - 1],
      ["board-layout.cy.tsx", refresh.COMPONENT_LISTED_FROM_S],
    ]);
    expect(refresh.componentEntries(every, measured)).toEqual([
      ["board-layout.cy.tsx", refresh.COMPONENT_LISTED_FROM_S],
      ["card-diorama.cy.tsx", shards.componentWeight("card-diorama.cy.tsx")],
      ["card-faces.cy.tsx", 721],
    ]);
  });

  it("a rendered table goes back into shard-specs.mjs in place of the one it holds, and the one it holds is what the script renders", () => {
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    const table = refresh.renderTable("COMPONENT_WEIGHTS", [
      ["card-faces.cy.tsx", 721],
      ["card-diorama.cy.tsx", 509],
    ]);
    expect(table).toBe('const COMPONENT_WEIGHTS = {\n  "card-faces.cy.tsx": 721, "card-diorama.cy.tsx": 509,\n};');
    const written = refresh.replaceTable(source, "COMPONENT_WEIGHTS", table);
    expect(written).toContain(table);
    expect(written.length).toBeLessThan(source.length);
    expect(written.match(/^const WEIGHTS = \{$/gm), "the other table is left as it was").toHaveLength(1);
    expect(() => refresh.replaceTable(source, "NO_SUCH_TABLE", table)).toThrow(/0 tables named NO_SUCH_TABLE/);

    // The table in the tree is one the script wrote: rendering its own entries changes nothing.
    const every = readdirSync(join(E2E, "cypress/component")).filter((name) => name.endsWith(".cy.tsx"));
    const held = refresh.renderTable("COMPONENT_WEIGHTS", refresh.componentEntries(every, new Map()));
    expect(refresh.replaceTable(source, "COMPONENT_WEIGHTS", held)).toBe(source);
  });

  it("no line of a rendered table is wider than the file's", () => {
    const entries = Array.from({ length: 40 }, (_unused, at): [string, number] => [`a-long-spec-name-${String(at)}.cy.tsx`, 100 + at]);
    const lines = refresh.renderTable("COMPONENT_WEIGHTS", entries).split("\n");
    expect(Math.max(...lines.map((line) => line.length))).toBeLessThanOrEqual(118);
    expect(lines.slice(1, -1).join(" ").match(/\.cy\.tsx/g)).toHaveLength(40);
  });

  it("a shard's time is its specs' measured seconds and the job's overhead, dealt by the table's weights", () => {
    const every = ["a.cy.tsx", "b.cy.tsx", "c.cy.tsx"];
    const weight = (spec: string): number => ({ "a.cy.tsx": 300, "b.cy.tsx": 200, "c.cy.tsx": 100 })[spec] ?? 0;
    const seconds = (spec: string): number => weight(spec) + 5;
    // Longest first, each to the lightest shard: a alone, then b and c together.
    expect(refresh.shardLoads(every, 2, weight, seconds, 60)).toEqual([365, 370]);
    expect(refresh.shardLoads(every, 3, weight, seconds, 60)).toEqual([365, 265, 165]);
  });

  it("#6320 the provenance render names the run range, the branch and the dates", () => {
    // Out of order on purpose: the helper sorts oldest to newest itself.
    const runs: RunInfo[] = [
      { id: "48093893129", createdAt: "2026-12-08T15:50:00Z" },
      { id: "46357766231", createdAt: "2026-11-30T09:12:00Z" },
      { id: "47123456789", createdAt: "2026-12-04T12:00:00Z" },
    ];
    const line = refresh.renderProvenance(runs, "_staging");
    expect(line).toBe(
      "over the 3 super runs on `_staging` from 46357766231 (2026-11-30) to 48093893129 (2026-12-08)",
    );
    expect(line).toContain("46357766231");
    expect(line).toContain("48093893129");
    expect(line).toContain("_staging");
    expect(line).toContain("2026-11-30");
    expect(line).toContain("2026-12-08");
    expect(line.indexOf("46357766231")).toBeLessThan(line.indexOf("48093893129"));
    expect(() => refresh.renderProvenance([], "_staging")).toThrow(/no runs/);
  });

  it("#6320 --write updates both tables and both provenance blocks from canned runs, and re-applying is a no-op", () => {
    const runs: RunInfo[] = [
      { id: "48093893129", createdAt: "2026-12-08T15:50:00Z" },
      { id: "46357766231", createdAt: "2026-11-30T09:12:00Z" },
      { id: "47123456789", createdAt: "2026-12-04T12:00:00Z" },
    ];
    const provenance = refresh.renderProvenance(runs, "_staging");
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    const weights = refresh.renderTable("WEIGHTS", [
      ["01", 82],
      ["02", 149],
    ]);
    const componentWeights = refresh.renderTable("COMPONENT_WEIGHTS", [
      ["board-layout.cy.tsx", 38],
      ["card-faces.cy.tsx", 721],
    ]);
    const apply = (text: string): string => {
      const tables = refresh.replaceTable(refresh.replaceTable(text, "WEIGHTS", weights), "COMPONENT_WEIGHTS", componentWeights);
      return refresh.replaceProvenance(refresh.replaceProvenance(tables, "WEIGHTS", provenance), "COMPONENT_WEIGHTS", provenance);
    };
    const once = apply(source);
    expect(once).toContain(weights);
    expect(once).toContain(componentWeights);
    expect(once).toContain(` * ${provenance}`);
    expect(once.match(/\[WEIGHTS provenance begin\]/g)).toHaveLength(1);
    expect(once.match(/\[WEIGHTS provenance end\]/g)).toHaveLength(1);
    expect(once.match(/\[COMPONENT_WEIGHTS provenance begin\]/g)).toHaveLength(1);
    expect(once.match(/\[COMPONENT_WEIGHTS provenance end\]/g)).toHaveLength(1);
    expect(apply(once)).toBe(once);
  });

  it("#7845 shard-specs.mjs stamps WEIGHTS and COMPONENT_WEIGHTS with the same super runs", () => {
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    // Red while the tables name different runs: the message shows both provenances and the refresh command.
    expect(refresh.provenanceDrift(source)).toBeUndefined();
  });

  it("#7845 the drift check passes when both blocks are stamped together and fails when only one is", () => {
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    const older = refresh.renderProvenance(
      [
        { id: "46357766231", createdAt: "2026-11-30T09:12:00Z" },
        { id: "48093893129", createdAt: "2026-12-08T15:50:00Z" },
      ],
      "_staging",
    );
    const newer = refresh.renderProvenance(
      [
        { id: "49619668446", createdAt: "2026-12-15T09:00:00Z" },
        { id: "49784291429", createdAt: "2026-12-16T09:00:00Z" },
      ],
      "_staging",
    );
    const both = (text: string, provenance: string): string =>
      refresh.replaceProvenance(refresh.replaceProvenance(text, "WEIGHTS", provenance), "COMPONENT_WEIGHTS", provenance);
    const together = both(source, newer);
    expect(refresh.readProvenance(together, "WEIGHTS")).toBe(newer);
    expect(refresh.readProvenance(together, "COMPONENT_WEIGHTS")).toBe(newer);
    expect(refresh.provenanceDrift(together)).toBeUndefined();
    // Whatever the date, two blocks stamped alike agree.
    expect(refresh.provenanceDrift(both(source, older))).toBeUndefined();

    const onlyWeights = refresh.replaceProvenance(both(source, older), "WEIGHTS", newer);
    const onlyComponent = refresh.replaceProvenance(both(source, newer), "COMPONENT_WEIGHTS", older);
    for (const drifted of [onlyWeights, onlyComponent]) {
      const message = refresh.provenanceDrift(drifted);
      expect(message).toContain(older);
      expect(message).toContain(newer);
      expect(message).toContain("node scripts/refresh-weights.mjs --write");
    }
    expect(refresh.provenanceDrift(onlyWeights)).toContain(`WEIGHTS: ${newer}`);
    expect(refresh.provenanceDrift(onlyWeights)).toContain(`COMPONENT_WEIGHTS: ${older}`);
  });

  it("#7845 the drift check throws on a missing or empty provenance block, so deleting one cannot pass as equal", () => {
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    const lines = source.split("\n");
    const without = lines.filter((line) => !line.includes("[COMPONENT_WEIGHTS provenance begin]")).join("\n");
    expect(() => refresh.provenanceDrift(without)).toThrow(/0 begins and 1 ends named COMPONENT_WEIGHTS/);
    const emptied = refresh.replaceProvenance(source, "WEIGHTS", "").replace(/^ \* $/m, "");
    expect(() => refresh.provenanceDrift(emptied)).toThrow(/WEIGHTS provenance block is empty/);
  });

  it("#6320 hand-written comment text outside the delimiters is byte-identical after --write", () => {
    const runs: RunInfo[] = [
      { id: "48100000000", createdAt: "2026-12-09T10:00:00Z" },
      { id: "46357766231", createdAt: "2026-11-30T09:12:00Z" },
    ];
    const provenance = refresh.renderProvenance(runs, "_staging");
    const source = readFileSync(join(E2E, "scripts/shard-specs.mjs"), "utf8");
    const weights = refresh.renderTable("WEIGHTS", [
      ["01", 82],
      ["02", 149],
    ]);
    const componentWeights = refresh.renderTable("COMPONENT_WEIGHTS", [
      ["board-layout.cy.tsx", 38],
      ["card-faces.cy.tsx", 721],
    ]);
    const tables = refresh.replaceTable(refresh.replaceTable(source, "WEIGHTS", weights), "COMPONENT_WEIGHTS", componentWeights);
    const after = refresh.replaceProvenance(refresh.replaceProvenance(tables, "WEIGHTS", provenance), "COMPONENT_WEIGHTS", provenance);
    const outsideOf = (text: string): string => {
      const kept: string[] = [];
      let inside = false;
      for (const line of text.split("\n")) {
        if (line.includes("provenance begin")) {
          inside = true;
          kept.push(line);
          continue;
        }
        if (line.includes("provenance end")) {
          inside = false;
          kept.push(line);
          continue;
        }
        if (!inside) kept.push(line);
      }
      return kept.join("\n");
    };
    expect(outsideOf(after)).toBe(outsideOf(tables));
    expect(outsideOf(after)).toContain("were estimates until these runs measured them");
    expect(outsideOf(after)).toContain("card-faces ran from 519 to 886 s across them");
  });

  it("the shard count it starts from is scripts/super-limits.toml's, which super.yml's component matrix reads and ci.yml's e2e-component matches", () => {
    const workflow = (name: string): string => readFileSync(join(E2E, "../.github/workflows", name), "utf8");
    const daily = refresh.limitsShards(readFileSync(join(E2E, "../scripts/super-limits.toml"), "utf8"), "component");
    expect(workflow("super.yml")).toContain("shard: ${{ fromJSON(needs.limits.outputs.component_shards) }}");
    expect(refresh.limitsShards("[shards]\nfuzz = 4\ncomponent = 5\n\n[minutes]\ncomponent = 40\n", "component")).toBe(5);
    expect(() => refresh.limitsShards("[minutes]\ncomponent = 40\n", "component")).toThrow(/no component under \[shards\]/);
    expect(daily).toBeGreaterThanOrEqual(3);
    expect(refresh.shardCount(workflow("ci.yml"), "e2e-component"), "ci.yml's comment says the two must match").toBe(daily);
    expect(refresh.shardCount("jobs:\n  component:\n    strategy:\n      matrix:\n        shard: [1, 2, 3, 4]\n", "component")).toBe(4);
    expect(() => refresh.shardCount(workflow("ci.yml"), "no-such-job")).toThrow(/no shard matrix under the job no-such-job/);
  });
});
