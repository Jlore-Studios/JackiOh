// R8940000: the device's map of games not yet counted: bounded, untrusted, and never this turn's attacks.

import { beforeAll, beforeEach, describe, expect, it } from "vitest";

import { dailyConstants, loadWasm } from "../wasm/index.ts";
import { GAME_LOGS_KEY, GAME_LOGS_MAX, GAME_LOGS_VERSION } from "./config.ts";
import { keepGameLog, readGameLog, takeGameLog } from "./gameLogs.ts";
import { EMPTY_LOG, logWith } from "./model.ts";

beforeAll(async () => {
  await loadWasm();
});

beforeEach(() => {
  window.localStorage.clear();
});

const log = logWith(EMPTY_LOG, "played", "core-001");

function held(): string[] {
  const stored = JSON.parse(window.localStorage.getItem(GAME_LOGS_KEY) ?? "{}") as { games?: { key: string }[] };
  return (stored.games ?? []).map((entry) => entry.key);
}

describe("R8940000 gameLogs", () => {
  it("R8940000 the map never holds more than its bound, the least recently written dropped first", () => {
    for (let game = 0; game < GAME_LOGS_MAX; game += 1) keepGameLog(`g-${String(game)}`, log, true);
    // Writing the oldest again makes it the newest.
    keepGameLog("g-0", log, false);
    keepGameLog("late", log, true);
    expect(held()).toHaveLength(GAME_LOGS_MAX);
    expect(readGameLog("g-1")).toBeNull();
    expect(readGameLog("g-0")).toEqual(log);
    expect(readGameLog("late")).toEqual(log);
  });

  it("R8940000 the bound is at least the daily games an account can run", () => {
    expect(GAME_LOGS_MAX).toBeGreaterThanOrEqual(dailyConstants().DAILY_MAX_ACTIVE_GAMES);
  });

  it("R8940000 an update never puts back an entry that was taken", () => {
    keepGameLog("g", log, true);
    expect(takeGameLog("g")).toBe("taken");
    expect(keepGameLog("g", log, false)).toBe(true);
    expect(takeGameLog("g")).toBe("absent");
  });

  it("R8940000 a malformed map or entry reads as not there, and a log missing a counter reads it empty", () => {
    for (const text of ["not json", "null", "[]", JSON.stringify({ v: GAME_LOGS_VERSION + 1, games: [{ key: "g", log }] })]) {
      window.localStorage.setItem(GAME_LOGS_KEY, text);
      expect(readGameLog("g")).toBeNull();
    }
    window.localStorage.setItem(
      GAME_LOGS_KEY,
      JSON.stringify({
        v: GAME_LOGS_VERSION,
        games: [
          null,
          { key: "bad", log: 3 },
          { key: "g", log: { played: { "core-001": 1, "core-002": -1, constructor: 1 }, seen: [1], turns: "4" } },
        ],
      }),
    );
    expect(readGameLog("bad")).toBeNull();
    expect(readGameLog("g")).toEqual(log);
  });

  it("R8940000 this turn's attackers are not kept", () => {
    keepGameLog("g", { ...log, attackers: { mine: 1 } }, true);
    expect(window.localStorage.getItem(GAME_LOGS_KEY)).not.toContain("mine");
    expect(readGameLog("g")?.attackers).toEqual({});
  });
});
