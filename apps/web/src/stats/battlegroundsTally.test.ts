import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { BATTLEGROUNDS_OPEN_GAMES_MAX, BATTLEGROUNDS_TALLY_KEY } from "./config.ts";
import { finishBattlegroundsGame, keepBattlegroundsGame } from "./battlegroundsCount.ts";
import { battlegroundsShare, readBattlegroundsGames, unsaved } from "./battlegroundsTally.ts";
import { dropPlayerStatsCache, readPlayerStats } from "./store.ts";

beforeEach(() => {
  window.localStorage.clear();
  unsaved.games = 0;
  dropPlayerStatsCache();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("R9961000 the share", () => {
  it("R9961000 the share is 0 with no games, 0 of 10, 0.7 at 7 of 10 and 1 at 10 of 10", () => {
    expect(battlegroundsShare(0, 0)).toBe(0);
    expect(battlegroundsShare(0, 10)).toBe(0);
    expect(battlegroundsShare(7, 3)).toBe(0.7);
    expect(battlegroundsShare(10, 0)).toBe(1);
  });
});

describe("R9961000 the count", () => {
  it("R9961000 a game counts once, only after it was seen live, and a malformed store reads as empty", () => {
    finishBattlegroundsGame("never-seen");
    expect(readBattlegroundsGames()).toBe(0);
    expect(keepBattlegroundsGame("a")).toBe(true);
    expect(keepBattlegroundsGame("a")).toBe(true);
    expect(readBattlegroundsGames()).toBe(0);
    finishBattlegroundsGame("a");
    finishBattlegroundsGame("a");
    expect(readBattlegroundsGames()).toBe(1);
    // The card game's tally is another count.
    expect(readPlayerStats().games).toBe(0);

    for (const bad of ["nonsense", "null", "[]", '{"v":2,"games":4}', '{"v":1,"games":-3,"open":[1]}']) {
      window.localStorage.setItem(BATTLEGROUNDS_TALLY_KEY, bad);
      expect(readBattlegroundsGames(), bad).toBe(0);
      finishBattlegroundsGame("b");
      expect(readBattlegroundsGames(), bad).toBe(0);
    }
  });

  it("R9961000 only the newest open games are kept", () => {
    for (let n = 0; n <= BATTLEGROUNDS_OPEN_GAMES_MAX; n += 1) keepBattlegroundsGame(`g${String(n)}`);
    finishBattlegroundsGame("g0");
    expect(readBattlegroundsGames()).toBe(0);
    finishBattlegroundsGame("g1");
    expect(readBattlegroundsGames()).toBe(1);
  });

  it("R9961000 where storage refuses, only the board that saw the game live counts it, in memory", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(keepBattlegroundsGame("a")).toBe(false);
    finishBattlegroundsGame("a");
    expect(readBattlegroundsGames()).toBe(0);
    finishBattlegroundsGame("a", true);
    expect(readBattlegroundsGames()).toBe(1);
  });
});
