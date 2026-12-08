// e2e/scripts/refresh-weights.mjs and e2e/scripts/flake-hunt.mjs (#6015): the weights a refresh reads out of
// the super run's job logs, and the flake hunt's arguments and its --only.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const E2E = join(HERE, "../../../../e2e");

type Measured = { spec: string; seconds: number; failed: boolean };

interface Refresh {
  durationSeconds: (text: string) => number | null;
  parseCypressLog: (log: string) => Measured[];
  median: (values: number[]) => number;
  e2eKey: (spec: string) => string;
  refreshedWeights: (measured: Measured[], old: Record<string, number>, key?: (spec: string) => string) => Record<string, number>;
}

interface Hunt {
  FLAKE_HUNT_RUNS: number;
  keepOnly: (source: string, only: string) => string;
  parseArgs: (argv: string[]) => { component: boolean; runs: number; only: string | null; browser: string; spec: string };
}

/** Two specs of a job's log as GitHub serves it: a timestamp before each line and Cypress's colours. */
const LOG = [
  "2026-11-30T01:25:21.5179805Z   \u001b[90mRunning:  \u001b[39m21-radiant-marks.cy.ts                                         \u001b[90m(5 of 10)\u001b[39m",
  "2026-11-30T01:25:22.0000000Z   │ Failing:      1                                                  │",
  "2026-11-30T01:25:22.0000000Z   │ \u001b[90mDuration:\u001b[39m     \u001b[90m1 minute, 5 seconds\u001b[39m                            │",
  "2026-11-30T01:25:23.0000000Z   Running:  54-private-lobby.cy.ts                                         (6 of 10)",
  "2026-11-30T01:25:24.0000000Z   │ Failing:      0                                                  │",
  "2026-11-30T01:25:24.0000000Z   │ Duration:     7 seconds                                          │",
  "2026-11-30T01:25:25.0000000Z   Running:  55-duos-2v2-lobby.cy.ts                                        (7 of 10)",
].join("\n");

describe("refresh-weights", () => {
  let refresh: Refresh;
  beforeAll(async () => {
    refresh = (await import(pathToFileURL(join(E2E, "scripts/refresh-weights.mjs")).href)) as Refresh;
  });

  it("reads Cypress's durations", () => {
    expect(refresh.durationSeconds("7 seconds")).toBe(7);
    expect(refresh.durationSeconds("1 second")).toBe(1);
    expect(refresh.durationSeconds("1 minute, 5 seconds")).toBe(65);
    expect(refresh.durationSeconds("3 minutes, 0 seconds")).toBe(180);
    expect(refresh.durationSeconds("1 hour, 2 minutes, 3 seconds")).toBe(3723);
    expect(refresh.durationSeconds("—")).toBeNull();
  });

  it("reads each spec's duration and whether it failed out of a job's log, and leaves out one the job never finished", () => {
    expect(refresh.parseCypressLog(LOG)).toEqual([
      { spec: "21-radiant-marks.cy.ts", seconds: 65, failed: true },
      { spec: "54-private-lobby.cy.ts", seconds: 7, failed: false },
    ]);
  });

  it("weighs each spec by its median over the runs it passed, and keeps the old weight of one never measured", () => {
    const measured: Measured[] = [
      { spec: "54-private-lobby.cy.ts", seconds: 7, failed: false },
      { spec: "54-private-lobby.cy.ts", seconds: 9, failed: false },
      { spec: "54-private-lobby.cy.ts", seconds: 400, failed: true },
      { spec: "21-radiant-marks.cy.ts", seconds: 0.2, failed: false },
    ];
    expect(refresh.refreshedWeights(measured, { "54": 1, "99": 5 }, refresh.e2eKey)).toEqual({ "21": 1, "54": 8, "99": 5 });
    expect(refresh.median([3, 1, 2])).toBe(2);
  });

  it("spec-weights.json holds whole seconds, and its e2e keys are spec numbers", () => {
    const weights = JSON.parse(readFileSync(join(E2E, "scripts/spec-weights.json"), "utf8")) as {
      e2e: Record<string, number>;
      component: Record<string, number>;
    };
    for (const key of Object.keys(weights.e2e)) expect(key).toMatch(/^\d\d$/);
    for (const key of Object.keys(weights.component)) expect(key).toMatch(/\.cy\.tsx$/);
    for (const seconds of [...Object.values(weights.e2e), ...Object.values(weights.component)]) {
      expect(Number.isInteger(seconds) && seconds >= 1).toBe(true);
    }
  });
});

describe("flake-hunt", () => {
  let hunt: Hunt;
  beforeAll(async () => {
    hunt = (await import(pathToFileURL(join(E2E, "scripts/flake-hunt.mjs")).href)) as Hunt;
  });

  it("runs a spec fifty times unless told otherwise", () => {
    expect(hunt.parseArgs(["54-private-lobby.cy.ts"])).toEqual({
      component: false,
      runs: hunt.FLAKE_HUNT_RUNS,
      only: null,
      browser: "chrome",
      spec: "54-private-lobby.cy.ts",
    });
    expect(hunt.FLAKE_HUNT_RUNS).toBe(50);
    expect(hunt.parseArgs(["--component", "--runs", "5", "--only", "B39", "deckbuilder-layout.cy.tsx"])).toMatchObject({
      component: true,
      runs: 5,
      only: "B39",
    });
    expect(() => hunt.parseArgs(["--runs", "0", "x.cy.ts"])).toThrow();
    expect(() => hunt.parseArgs([])).toThrow();
  });

  it("--only skips every test whose title lacks the text, and refuses text no title holds", () => {
    const source = ['it("R277 a Math Equation", () => {});', "  it('R280 KY', () => {});", 'cy.get("x").it("no");'].join("\n");
    expect(hunt.keepOnly(source, "R277")).toBe(
      ['it("R277 a Math Equation", () => {});', "  it.skip('R280 KY', () => {});", 'cy.get("x").it("no");'].join("\n"),
    );
    expect(() => hunt.keepOnly(source, "R999")).toThrow();
  });
});
