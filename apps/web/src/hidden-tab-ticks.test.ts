// R6516000: every repeating timer is the one clock hook (`game/visibleNow.ts`), `pollWhileVisible` (`game/net.ts`),
// or a KEEPS_RUNNING row saying why a hidden tab still runs it. A display-only redraw that is none of these would draw
// with nobody looking (the six clocks #6392, #6449, #6450 and #6451 fixed one at a time).
//
// What it cannot see: a `setTimeout` that re-arms itself, and `requestAnimationFrame` loops (browsers already pause
// those in a hidden tab).

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";
import { files } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));

/** The guard itself: the clock hook and the paced poll. */
const GUARDS: readonly string[] = ["game/visibleNow.ts", "game/net.ts"];

/** A file that keeps intervals running in a hidden tab: how many and why, naming the ruling. */
const KEEPS_RUNNING: Readonly<Record<string, { count: number; why: string }>> = {
  "net/steadyInterval.ts": { count: 1, why: "the page's timer a wait falls back to with no worker; its callers have rows of their own (R8986000)" },
  "net/steadyInterval.worker.ts": { count: 1, why: "the worker's ticks, one interval a wait; a steadyInterval call is counted where it is written (R8986000)" },
  "net/liveGame.ts": { count: 1, why: "the shared queue-ticket wait's read keeps its ticket alive, which the server expires (R897000, R3205000)" },
  "puzzles/BattleScreen.tsx": { count: 1, why: "the Rush queue's ask keeps the player's place, which the server drops when it goes unheard (R8359003)" },
  "routes/play.tsx": { count: 1, why: "the population read is not paused (R3207000)" },
  "routes/series.tsx": { count: 1, why: "the series pick's read: its clock expires the pick whichever tab is open (R333, R3205000)" },
  "lobby/LobbyScreen.tsx": { count: 1, why: "the start countdown sends each member to the board, hidden or not (R3730002, R3205000)" },
  "lobby/shared.tsx": { count: 1, why: "the lobbies' socket-down read sends each member to the board, hidden or not (R3730002, R3205000)" },
  "game/Clock.tsx": { count: 1, why: "the turn clock feeds the alarms, which plan ahead while the tab is hidden (R506)" },
  "game/DeadlineAlarm.tsx": { count: 1, why: "the shop's and a Rush's alarm, which plans ahead while the tab is hidden (R506)" },
  "duos/DuosRoute.tsx": { count: 1, why: "the Duos clocks feed the alarms, which plan ahead while the tab is hidden (R506, R439)" },
  "auth/cooldown.ts": { count: 1, why: "stops at its deadline and reads again on show (R3205000)" },
  "packs/PackOpening.tsx": { count: 1, why: "runs only while a finger holds a pack (R6516000)" },
  "notfound/NotFoundPlay.tsx": { count: 1, why: "a short settle animation that ends by itself (R6516000)" },
  "stats/StatShowcase.tsx": { count: 1, why: "skips its tick while the tab is hidden (R3205000)" },
  "routes/landing.tsx": { count: 1, why: "skips its tick while the tab is hidden (R3205000)" },
  "stats/LoadProgress.tsx": { count: 1, why: "skips its tick while the tab is hidden (R3205000)" },
  "tutorial/Coach.tsx": { count: 1, why: "a layout tracker that sets nothing when nothing moved (R6516000)" },
};

/**
 * A line of code that opens an interval: not a comment's mention of one. A `steadyInterval` (R8986000) is one
 * the browser does not slow in a hidden tab, so each call counts; its own declaration opens none.
 */
const INTERVAL = /\bsetInterval\(|(?<!function )\bsteadyInterval\(/;

export function intervalLines(text: string): number[] {
  const lines: number[] = [];
  text.split("\n").forEach((line, index) => {
    const trimmed = line.trim();
    if (trimmed.startsWith("//") || trimmed.startsWith("*") || trimmed.startsWith("/*")) return;
    if (INTERVAL.test(line)) lines.push(index + 1);
  });
  return lines;
}

/** What is wrong with `sources` (path from src/ to text) against `table`, one sentence each. */
export function findings(
  sources: Readonly<Record<string, string>>,
  table: Readonly<Record<string, { count: number; why: string }>>,
  guards: readonly string[],
): string[] {
  const out: string[] = [];
  for (const [path, text] of Object.entries(sources)) {
    if (guards.includes(path)) continue;
    const lines = intervalLines(text);
    const row = table[path];
    if (lines.length === 0) continue;
    if (row === undefined) {
      out.push(`${path}:${String(lines[0])} runs a setInterval that is not the clock hook, pollWhileVisible or a KEEPS_RUNNING row`);
    } else if (row.count !== lines.length) {
      out.push(`${path}:${String(lines[0])} holds ${String(lines.length)} intervals, its KEEPS_RUNNING row says ${String(row.count)}`);
    }
  }
  for (const path of Object.keys(table)) {
    if ((sources[path] === undefined || intervalLines(sources[path]).length === 0) && !guards.includes(path)) {
      out.push(`${path}: a KEEPS_RUNNING row for a file with no interval`);
    }
  }
  return out;
}

const SOURCES: Record<string, string> = {};
for (const path of files(SRC, ".ts").concat(files(SRC, ".tsx"))) {
  const name = relative(SRC, path).replaceAll("\\", "/");
  if (/\.(test|spec)\.tsx?$/.test(name)) continue;
  SOURCES[name] = readFileSync(join(SRC, name), "utf8");
}

describe("hidden-tab ticks (R6516000)", () => {
  it("R6516000 every repeating timer is the hook, a paced poll, or a reasoned row", () => {
    expect(findings(SOURCES, KEEPS_RUNNING, GUARDS)).toEqual([]);
  });

  it("R6516000 every KEEPS_RUNNING row gives its reason", () => {
    for (const [path, row] of Object.entries(KEEPS_RUNNING)) {
      expect(row.why.length, path).toBeGreaterThan(0);
      expect(row.why, path).toMatch(/\bR\d+/);
    }
  });

  it("R6516000 the scan flags an unlisted interval, naming file and line", () => {
    const planted = { "planted/Clock.tsx": "const a = 1;\nconst timer = window.setInterval(() => setNow(Date.now()), 1000);\n" };
    expect(findings(planted, {}, GUARDS)).toEqual([expect.stringContaining("planted/Clock.tsx:2")]);
    expect(findings({ "planted/Clock.tsx": "x\nsetInterval(a, 1)\nsetInterval(b, 1)\n" }, { "planted/Clock.tsx": { count: 1, why: "R1" } }, GUARDS)).toEqual([
      expect.stringContaining("planted/Clock.tsx:2"),
    ]);
    expect(findings({ "planted/Clock.tsx": "// setInterval(a, 1) in a comment\n" }, {}, GUARDS)).toEqual([]);
  });

  it("R8986000 the scan counts a steadyInterval as an interval", () => {
    const planted = { "planted/poll.ts": "const a = 1;\nconst stop = steadyInterval(read, 2000);\n" };
    expect(findings(planted, {}, GUARDS)).toEqual([expect.stringContaining("planted/poll.ts:2")]);
    expect(findings({ "planted/poll.ts": "export function steadyInterval(run, everyMs) {}\n" }, {}, GUARDS)).toEqual([]);
  });

  it("R6516000 the guard pair is written only in the hook", () => {
    const pair = /visibilityState === "hidden"\) return;\s*set\w+\(/;
    const holders = Object.entries(SOURCES)
      .filter(([, text]) => pair.test(text) && INTERVAL.test(text))
      .map(([path]) => path);
    // `pollWhileVisible` and the three local skips the table names keep their own guard.
    for (const path of holders) expect([...GUARDS, ...Object.keys(KEEPS_RUNNING)], path).toContain(path);
  });
});
