// B15, B18–B21 (DR14 part D, #2705): the device store. The run bindings are the fixtures' scripted ones,
// so this proves what the store keeps, folds back, settles and refuses.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { RunAction, RunContent, RunFile, RunState } from "@jackioh/run";

import { DUNGEON_ELAPSED_MIN_MS, DUNGEON_HELD_KEY, DUNGEON_HISTORY_KEY, DUNGEON_PROGRESS_KEY, DUNGEON_RUN_KEY } from "./config.ts";
import { readerName } from "../cards/chinese.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { clearStoredRunFight } from "../practice/saveStore.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { __resetDungeonForTests, dailyRunNumber, readRunHistory, useDungeon, type Dungeon } from "./store.ts";
import {
  CONTENT,
  CONTENT_B,
  EXTRACTABLE,
  ZERO_STATS,
  resetBindings,
  runState,
  seedFrom,
  setupOf,
  unlocks,
  wasmBindings,
} from "./test/fixtures.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).wasmBindings,
}));

vi.mock("../practice/saveStore.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  clearStoredRunFight: vi.fn(),
}));

const DAY = "2026-11-01";
const NEXT_DAY = "2026-11-02";
const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;

function advance(ms: number): void {
  vi.setSystemTime(Date.now() + ms);
}

/** The page closes (or goes to the back-forward cache). */
function pagehide(): void {
  act(() => {
    window.dispatchEvent(new Event("pagehide"));
  });
}

/** Undefined where the device holds none. */
function keptElapsed(): number | undefined {
  return (stored(DUNGEON_RUN_KEY) as { elapsedMs?: number } | null)?.elapsedMs;
}

function keepRun(over: Record<string, unknown> = {}): void {
  window.localStorage.setItem(
    DUNGEON_RUN_KEY,
    JSON.stringify({ v: 1, file: { setup: setupOf(), unlocks: unlocks(), log: [] }, startedAt: Date.now(), daily: false, ...over }),
  );
}

function stored(key: string): unknown {
  const raw = window.localStorage.getItem(key);
  return raw === null ? null : (JSON.parse(raw) as unknown);
}

function mount(): { current: Dungeon } {
  const { result } = renderHook(() => useDungeon());
  return {
    get current() {
      return result.current;
    },
  };
}

/** As a page that has just loaded finds it: nothing of the last page in memory. */
function reload(): { current: Dungeon } {
  cleanup();
  __resetDungeonForTests();
  return mount();
}

/** As a handler runs it, so the hook renders what it changed. */
function press<T>(verb: () => T): T {
  let answer: T | undefined;
  act(() => {
    answer = verb();
  });
  return answer as T;
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(`${DAY}T12:00:00Z`));
  window.localStorage.clear();
  __resetDungeonForTests();
  resetBindings();
});

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
  vi.restoreAllMocks();
  __resetDungeonForTests();
});

describe("the store's start", () => {
  it("starts a run on the content and the unlocks, and keeps its file on the device", () => {
    const dungeon = mount();
    expect(dungeon.current.run).toBeNull();
    expect(dungeon.current.elapsedMs).toBeNull();
    expect(dungeon.current.resumedAt).toBeNull();
    expect(dungeon.current.progress).toEqual({ unlocks: unlocks(), embers: 0 });
    expect(dungeon.current.content).toBe(CONTENT);

    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();

    expect(wasmBindings.runCheckSetup).toHaveBeenCalledWith(setupOf(), unlocks(), CONTENT);
    expect(wasmBindings.runCreate).toHaveBeenCalledWith(setupOf(), unlocks(), CONTENT);
    expect(dungeon.current.run?.seed).toBe("ABCDEF");
    expect(dungeon.current.elapsedMs).toBe(0);
    expect(dungeon.current.resumedAt).toBe(Date.now());
    expect(stored(DUNGEON_RUN_KEY)).toEqual({
      v: 1,
      file: { setup: setupOf(), unlocks: unlocks(), log: [] },
      startedAt: Date.now(),
      daily: false,
      catalog: "test-catalog",
      extractedCards: [],
      extractedArtifacts: [],
      elapsedMs: 0,
    });
  });

  it("relays the run's refusal of a setup, and of its creation, word for word", () => {
    const dungeon = mount();

    wasmBindings.runCheckSetup.mockReturnValue("traininggrounds-005 is not unlocked: extract it at a mini-boss first");
    expect(press(() => dungeon.current.start(setupOf()))?.say()).toBe(
      "traininggrounds-005 is not unlocked: extract it at a mini-boss first",
    );
    expect(wasmBindings.runCreate).not.toHaveBeenCalled();

    wasmBindings.runCheckSetup.mockReturnValue(null);
    wasmBindings.runCreate.mockReturnValue({ error: "the content has no Boss enemy" });
    expect(press(() => dungeon.current.start(setupOf()))?.say()).toBe("the content has no Boss enemy");

    expect(dungeon.current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
  });

  it("starts no second run while one is in progress", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    wasmBindings.runCreate.mockClear();

    expect(press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })))?.say()).toBe("Finish or abandon the run in progress first.");

    expect(wasmBindings.runCreate).not.toHaveBeenCalled();
    expect(dungeon.current.run?.seed).toBe("ABCDEF");
  });
});

describe("B19 a run in progress survives a reload", () => {
  it("B19 a run in progress survives reload by folding its RunFile", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ curses: ["heavy-hands"] })));
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    expect(dungeon.current.run?.phase).toEqual({ phase: "fight" });
    const startedAt = Date.now();

    const file: RunFile = {
      setup: setupOf({ curses: ["heavy-hands"] }),
      unlocks: unlocks(),
      log: [{ type: "go", col: 1 }],
    };
    expect(stored(DUNGEON_RUN_KEY)).toEqual({
      v: 1,
      file,
      startedAt,
      daily: false,
      catalog: "test-catalog",
      extractedCards: [],
      extractedArtifacts: [],
    elapsedMs: 0,
    });

    // The page closes first, as a reload's does (R3502000).
    window.dispatchEvent(new Event("pagehide"));
    vi.setSystemTime(new Date(`${DAY}T18:00:00Z`));
    wasmBindings.runFold.mockClear();
    const again = reload();
    expect(wasmBindings.runFold).toHaveBeenCalledTimes(1);
    expect(wasmBindings.runFold).toHaveBeenCalledWith(file, CONTENT);
    expect(again.current.run).toEqual(dungeon.current.run);
    expect(again.current.run?.phase).toEqual({ phase: "fight" });
    expect(again.current.run?.row).toBe(0);
    // From the time played, not the hours the page was closed.
    expect(again.current.elapsedMs).toBe(0);
    expect(again.current.resumedAt).toBe(Date.now());

    expect(press(() => again.current.act({ type: "fightOver", won: true, hp: 20, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 }))).toBeNull();
    expect(again.current.run?.phase).toEqual({ phase: "map" });
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toHaveLength(2);
  });

  it("#3587 the store keeps the columns stepped onto as the map's walked trail", () => {
    const dungeon = mount();
    expect(dungeon.current.trail).toEqual([]);
    press(() => dungeon.current.start(setupOf()));
    expect(dungeon.current.trail).toEqual([]);
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    expect(dungeon.current.trail).toEqual([1]);
    window.dispatchEvent(new Event("pagehide"));
    expect(reload().current.trail).toEqual([1]);
  });

  it("R3496000 a kept run that will not fold settles once as lost and banks its extractions", () => {
    window.localStorage.setItem(DUNGEON_PROGRESS_KEY, JSON.stringify({ v: 1, unlocks: unlocks({ level: 3 }), embers: 7, daily: null }));
    const file: RunFile = {
      setup: setupOf({ seed: "QWERTY" }),
      unlocks: unlocks(),
      log: [{ type: "go", col: 0 }],
    };
    window.localStorage.setItem(
      DUNGEON_RUN_KEY,
      JSON.stringify({
        v: 1,
        file,
        // A day away after five minutes played: the record holds the five.
        startedAt: Date.now() - 24 * HOUR_MS,
        elapsedMs: 5 * MINUTE_MS,
        daily: false,
        catalog: "test-catalog",
        extractedCards: [EXTRACTABLE, "not-a-card"],
        extractedArtifacts: [],
      }),
    );
    wasmBindings.runFold.mockReturnValue({ error: "step 0: row 0 has no node 1" });
    const dungeon = mount();

    // Only the run goes: the progress stays bar what it extracted.
    expect(dungeon.current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(dungeon.current.progress).toEqual({ unlocks: unlocks({ level: 3, cards: [EXTRACTABLE] }), embers: 7 });
    // Lost with no row and no score: the unfoldable path never scores.
    expect(readRunHistory()).toEqual([
      expect.objectContaining({ seed: "QWERTY", won: false, rowReached: 0, score: 0, embers: 0, timeMs: 5 * MINUTE_MS, stats: ZERO_STATS }),
    ]);
    // Holds ZERO_STATS to its name: every counter at zero.
    expect(Object.values(ZERO_STATS).every((count) => count === 0)).toBe(true);
    expect(wasmBindings.runScore).not.toHaveBeenCalled();
    expect(wasmBindings.runEmbers).not.toHaveBeenCalled();
    expect(stored(DUNGEON_HISTORY_KEY)).toEqual({ v: 1, runs: readRunHistory() });
    expect(dungeon.current.notice).toBe("patchEndedRun");
    const again = reload();
    expect(again.current.notice).toBeNull();
    expect(readRunHistory()).toHaveLength(1);
  });

  it("R3496000 the patch notice goes once a new run starts", () => {
    const file: RunFile = { setup: setupOf({ seed: "QWERTY" }), unlocks: unlocks(), log: [{ type: "go", col: 0 }] };
    window.localStorage.setItem(
      DUNGEON_RUN_KEY,
      JSON.stringify({ v: 1, file, startedAt: Date.now(), elapsedMs: 0, daily: false, catalog: "test-catalog", extractedCards: [], extractedArtifacts: [] }),
    );
    wasmBindings.runFold.mockReturnValue({ error: "step 0: row 0 has no node 1" });
    const dungeon = mount();
    expect(dungeon.current.notice).not.toBeNull();
    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    expect(dungeon.current.notice).toBeNull();
    dungeon.current.abandon();
    expect(dungeon.current.notice).toBeNull();
  });

  it("R3496000 a run kept under version A folds on A's content after the build moves to B", () => {
    wasmBindings.catalogVersion.mockReturnValue("catalog-a");
    const dungeon = mount();
    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    const file = (stored(DUNGEON_RUN_KEY) as { file: RunFile }).file;
    expect(stored(DUNGEON_RUN_KEY)).toEqual(expect.objectContaining({ catalog: "catalog-a" }));

    // Catalog B's patch reshuffles the deal.
    wasmBindings.catalogVersion.mockReturnValue("catalog-b");
    wasmBindings.runContent.mockReturnValue(CONTENT_B);
    wasmBindings.runContentAt.mockImplementation((version: string) => (version === "catalog-a" ? CONTENT : null));
    const again = reload();

    expect(wasmBindings.runFold).toHaveBeenCalledWith(file, CONTENT);
    expect(again.current.run).toEqual(dungeon.current.run);
    expect(again.current.content).toBe(CONTENT);
    expect(again.current.run?.phase).toEqual({ phase: "fight" });
    // And plays on from A's content, not B's.
    wasmBindings.runReduce.mockClear();
    expect(press(() => again.current.act({ type: "fightOver", won: true, hp: 20, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 }))).toBeNull();
    expect(wasmBindings.runReduce).toHaveBeenCalledWith(expect.anything(), CONTENT, expect.anything());
  });

  it("R3496000 a kept run written before versions loads as today's", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    const kept = stored(DUNGEON_RUN_KEY) as { file: RunFile; startedAt: number };
    window.localStorage.setItem(DUNGEON_RUN_KEY, JSON.stringify({ v: 1, file: kept.file, startedAt: kept.startedAt, daily: false }));
    wasmBindings.runFold.mockClear();
    wasmBindings.runContentAt.mockClear();

    const again = reload();
    expect(wasmBindings.runFold).toHaveBeenCalledWith(kept.file, CONTENT);
    expect(wasmBindings.runContentAt).not.toHaveBeenCalled();
    expect(again.current.run?.seed).toBe("ABCDEF");
  });

  it("R3496000 a kept run whose version this build does not carry settles once as lost", () => {
    const file: RunFile = {
      setup: setupOf({ seed: "QWERTY" }),
      unlocks: unlocks(),
      log: [],
    };
    window.localStorage.setItem(
      DUNGEON_RUN_KEY,
      JSON.stringify({
        v: 1,
        file,
        startedAt: Date.now() - 24 * HOUR_MS,
        elapsedMs: 2 * MINUTE_MS,
        daily: false,
        catalog: "v0.0.0-unknown",
        extractedCards: [EXTRACTABLE],
        extractedArtifacts: ["locked-sigil", "not-a-relic"],
      }),
    );
    const dungeon = mount();

    expect(wasmBindings.runFold).not.toHaveBeenCalled();
    expect(dungeon.current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(dungeon.current.progress.unlocks).toEqual(unlocks({ cards: [EXTRACTABLE], artifacts: ["locked-sigil"] }));
    expect(readRunHistory()).toEqual([
      expect.objectContaining({ seed: "QWERTY", mode: "sandbox", won: false, score: 0, embers: 0, timeMs: 2 * MINUTE_MS }),
    ]);
    expect(wasmBindings.runScore).not.toHaveBeenCalled();
    expect(wasmBindings.runEmbers).not.toHaveBeenCalled();
    expect(dungeon.current.notice).toBe("patchEndedRun");
  });

  it("R3496000 a kept run the version bindings throw on is dropped silently, never settled", () => {
    const file: RunFile = {
      setup: setupOf({ seed: "QWERTY" }),
      unlocks: unlocks(),
      log: [],
    };
    const kept = {
      v: 1,
      file,
      startedAt: Date.now(),
      daily: false,
      catalog: "catalog-a",
      extractedCards: [EXTRACTABLE],
      extractedArtifacts: [],
    };
    // `runContentAt` throwing is transient: dropped, never settled.
    window.localStorage.setItem(DUNGEON_RUN_KEY, JSON.stringify(kept));
    wasmBindings.runContentAt.mockImplementation(() => {
      throw new Error("the engine is not loaded");
    });
    const dropped = mount();
    expect(wasmBindings.runFold).not.toHaveBeenCalled();
    expect(dropped.current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(readRunHistory()).toEqual([]);
    expect(dropped.current.notice).toBeNull();
    expect(dropped.current.progress).toEqual({ unlocks: unlocks(), embers: 0 });
    cleanup();

    // `catalogVersion` throwing drops before `runContentAt` is reached.
    window.localStorage.setItem(DUNGEON_RUN_KEY, JSON.stringify(kept));
    __resetDungeonForTests();
    resetBindings();
    wasmBindings.catalogVersion.mockImplementation((): string => {
      throw new Error("the engine is not loaded");
    });
    const droppedAgain = mount();
    expect(wasmBindings.runContentAt).not.toHaveBeenCalled();
    expect(wasmBindings.runFold).not.toHaveBeenCalled();
    expect(droppedAgain.current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(readRunHistory()).toEqual([]);
    expect(droppedAgain.current.notice).toBeNull();
  });

  it("B19 a kept run the binding throws on, or of a shape nothing wrote, is dropped too", () => {
    window.localStorage.setItem(DUNGEON_RUN_KEY, JSON.stringify({ v: 1, file: { setup: 3 } }));
    expect(mount().current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(wasmBindings.runFold).not.toHaveBeenCalled();
    cleanup();

    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    wasmBindings.runFold.mockImplementation(() => {
      throw new Error("the engine is not loaded");
    });
    expect(reload().current.run).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
  });
});

describe("the store's act", () => {
  it("answers the run's refusal and changes nothing", () => {
    const dungeon = mount();
    expect(press(() => dungeon.current.act({ type: "go", col: 0 }))?.say()).toBe("No run is in progress.");

    press(() => dungeon.current.start(setupOf()));
    const before = stored(DUNGEON_RUN_KEY);
    expect(press(() => dungeon.current.act({ type: "leave" }))?.say()).toBe("there is nothing to leave");

    expect(stored(DUNGEON_RUN_KEY)).toEqual(before);
    expect(dungeon.current.run?.phase).toEqual({ phase: "map" });
    expect(dungeon.current.run?.rngCursor).toBe(0);
  });

  it("answers a binding that throws, as a refusal", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    wasmBindings.runReduce.mockImplementation(() => {
      throw new Error("the run's JSON would not parse");
    });

    expect(press(() => dungeon.current.act({ type: "go", col: 0 }))?.say()).toBe("the run's JSON would not parse");
    expect(dungeon.current.run?.phase).toEqual({ phase: "map" });
  });
});

describe("B20 a finished run", () => {
  it("B20 a won run settles extractions Embers and history", () => {
    window.localStorage.setItem(
      DUNGEON_PROGRESS_KEY,
      JSON.stringify({ v: 1, unlocks: unlocks({ level: 2, cards: ["traininggrounds-009"], artifacts: ["lucky-coin"] }), embers: 5, daily: null }),
    );
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY", curses: ["heavy-hands", "frail"] })));
    expect(dungeon.current.timeMs).toBeNull();

    // Won on the 12th row, having extracted a card and a relic.
    const won: RunState = runState({
      seed: "QWERTY",
      row: 11,
      curses: ["heavy-hands", "frail"],
      extractedCards: [EXTRACTABLE, "traininggrounds-009"],
      extractedArtifacts: ["locked-sigil"],
      phase: { phase: "won" },
      stats: { ...ZERO_STATS, fightsWon: 9, bossesWon: 1, turns: 40 },
    });
    wasmBindings.runReduce.mockReturnValue({ state: won });
    wasmBindings.runScore.mockReturnValue(250);
    vi.setSystemTime(new Date(`${DAY}T12:05:30Z`));

    expect(press(() => dungeon.current.act({ type: "fightOver", won: true, hp: 12, damageDealt: 90, healingDone: 4, cardsDrawn: 30, turns: 6 }))).toBeNull();

    // What it extracted joins the unlocks, once; its Embers join the balance; the level is kept.
    expect(dungeon.current.progress).toEqual({
      unlocks: unlocks({ level: 2, cards: ["traininggrounds-009", EXTRACTABLE], artifacts: ["lucky-coin", "locked-sigil"] }),
      embers: 30,
    });
    expect(stored(DUNGEON_PROGRESS_KEY)).toEqual({
      v: 1,
      unlocks: unlocks({ level: 2, cards: ["traininggrounds-009", EXTRACTABLE], artifacts: ["lucky-coin", "locked-sigil"] }),
      embers: 30,
      daily: null,
    });
    expect(wasmBindings.runScore).toHaveBeenCalledWith(won, CONTENT);
    expect(wasmBindings.runEmbers).toHaveBeenCalledWith(250);
    const record = {
      seed: "QWERTY",
      daily: false,
      mode: "sandbox",
      curses: ["heavy-hands", "frail"],
      cursePoints: 5,
      rowReached: 12,
      won: true,
      score: 250,
      embers: 25,
      timeMs: 330_000,
      endedAt: `${DAY}T12:05:30.000Z`,
      stats: { ...ZERO_STATS, fightsWon: 9, bossesWon: 1, turns: 40 },
    };
    expect(readRunHistory()).toEqual([record]);
    expect(stored(DUNGEON_HISTORY_KEY)).toEqual({ v: 1, runs: [record] });
    // No longer kept, but on the screen until it is left.
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(dungeon.current.run?.phase).toEqual({ phase: "won" });
    expect(dungeon.current.timeMs).toBe(record.timeMs);

    // It pays once: no more actions, and leaving records nothing more.
    wasmBindings.runReduce.mockClear();
    expect(press(() => dungeon.current.act({ type: "leave" }))?.say()).toBe("The run is over.");
    expect(wasmBindings.runReduce).not.toHaveBeenCalled();
    press(() => dungeon.current.abandon());
    expect(dungeon.current.run).toBeNull();
    expect(dungeon.current.timeMs).toBeNull();
    expect(dungeon.current.progress.embers).toBe(30);
    expect(readRunHistory()).toHaveLength(1);

    const again = reload();
    expect(again.current.run).toBeNull();
    expect(again.current.progress.embers).toBe(30);
    expect(readRunHistory()).toEqual([record]);
  });

  it("B20 a lost fight is a run lost, a row reached and no extraction", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })));
    press(() => dungeon.current.act({ type: "go", col: 0 }));
    wasmBindings.runScore.mockReturnValue(37);

    press(() => dungeon.current.act({ type: "fightOver", won: false, hp: 0, damageDealt: 3, healingDone: 0, cardsDrawn: 5, turns: 2 }));

    expect(dungeon.current.run?.phase).toEqual({ phase: "dead" });
    expect(readRunHistory()).toEqual([expect.objectContaining({ seed: "QWERTY", won: false, rowReached: 1, score: 37, embers: 3 })]);
    expect(dungeon.current.progress.embers).toBe(3);
    expect(dungeon.current.progress.unlocks).toEqual(unlocks());
  });

  it("B20 abandon records a loss and clears the run", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })));

    press(() => dungeon.current.abandon());

    expect(wasmBindings.runReduce).toHaveBeenLastCalledWith(expect.anything(), CONTENT, { type: "abandon" });
    expect(dungeon.current.run).toBeNull();
    expect(dungeon.current.elapsedMs).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    // Abandoning before the first step still scores and pays Embers.
    expect(readRunHistory()).toEqual([expect.objectContaining({ seed: "QWERTY", won: false, rowReached: 0, score: 120, embers: 12 })]);

    // With no run on, nothing is recorded.
    press(() => dungeon.current.abandon());
    expect(readRunHistory()).toHaveLength(1);
    expect(reload().current.run).toBeNull();
  });

  it("B20 the history is a copy, oldest first", () => {
    const dungeon = mount();
    for (const seed of ["AAAAAA", "BBBBBB"]) {
      press(() => dungeon.current.start(setupOf({ seed })));
      press(() => dungeon.current.abandon());
    }

    const history = readRunHistory();
    expect(history.map((record) => record.seed)).toEqual(["AAAAAA", "BBBBBB"]);
    history.pop();
    expect(readRunHistory()).toHaveLength(2);
  });

  it("B20 run history survives unreadable storage", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })));
    press(() => dungeon.current.abandon());
    expect(readRunHistory()).toHaveLength(1);

    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(readRunHistory()).toEqual([expect.objectContaining({ seed: "QWERTY" })]);
  });
});

describe("B18 the starting deck's level", () => {
  it("B18 buyLevel spends runLevelCost", () => {
    window.localStorage.setItem(DUNGEON_PROGRESS_KEY, JSON.stringify({ v: 1, unlocks: unlocks(), embers: 30, daily: null }));
    const dungeon = mount();

    expect(press(() => dungeon.current.buyLevel())).toBeNull();
    expect(wasmBindings.runLevelCost).toHaveBeenCalledWith(1);
    expect(dungeon.current.progress).toEqual({ unlocks: unlocks({ level: 2 }), embers: 20 });
    expect(stored(DUNGEON_PROGRESS_KEY)).toEqual({ v: 1, unlocks: unlocks({ level: 2 }), embers: 20, daily: null });

    expect(press(() => dungeon.current.buyLevel())?.say()).toBe("You need 25 Embers to raise your starting deck.");
    expect(dungeon.current.progress).toEqual({ unlocks: unlocks({ level: 2 }), embers: 20 });

    // The top of the ladder has no next level, however many Embers.
    window.localStorage.setItem(DUNGEON_PROGRESS_KEY, JSON.stringify({ v: 1, unlocks: unlocks({ level: 6 }), embers: 999, daily: null }));
    const top = reload();
    expect(press(() => top.current.buyLevel())?.say()).toBe("Your starting deck is at its top level.");
    expect(top.current.progress.embers).toBe(999);
  });

  it("B18 a level bought during a run is not lost when the run is over", () => {
    window.localStorage.setItem(DUNGEON_PROGRESS_KEY, JSON.stringify({ v: 1, unlocks: unlocks(), embers: 10, daily: null }));
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    press(() => dungeon.current.buyLevel());

    press(() => dungeon.current.abandon());

    expect(dungeon.current.progress.unlocks.level).toBe(2);
    expect(dungeon.current.progress.embers).toBe(12);
  });
});

describe("B21 the run's content", () => {
  it("B21 the content is built once, however often a run starts or ends", () => {
    const dungeon = mount();
    const calls = wasmBindings.runContent.mock.calls.length;

    press(() => dungeon.current.start(setupOf()));
    press(() => dungeon.current.abandon());

    expect(wasmBindings.runContent.mock.calls.length).toBe(calls);
  });
});

describe("B15 the daily run's number", () => {
  it("B15 daily starts advance only that day's number", () => {
    const dungeon = mount();
    const daily = (n: number, date = DAY): string => seedFrom(`daily:${date}:${String(n)}`);
    expect(dailyRunNumber(DAY)).toBe(1);

    expect(press(() => dungeon.current.start(setupOf({ seed: daily(1) })))).toBeNull();
    expect(dailyRunNumber(DAY)).toBe(2);
    expect(stored(DUNGEON_PROGRESS_KEY)).toEqual(expect.objectContaining({ daily: { date: DAY, started: 1 } }));
    press(() => dungeon.current.abandon());
    expect(readRunHistory().map((record) => record.daily)).toEqual([true]);

    // A random or typed seed, and a refused start, take no number.
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })));
    press(() => dungeon.current.abandon());
    wasmBindings.runCheckSetup.mockReturnValueOnce("a starting deck holds 10 cards, not 9");
    press(() => dungeon.current.start(setupOf({ seed: daily(2) })));
    expect(dailyRunNumber(DAY)).toBe(2);
    expect(readRunHistory().map((record) => record.daily)).toEqual([true, false]);

    expect(press(() => dungeon.current.start(setupOf({ seed: daily(2) })))).toBeNull();
    press(() => dungeon.current.abandon());
    expect(dailyRunNumber(DAY)).toBe(3);

    // Kept on the device; the next day starts again from the first.
    reload();
    expect(dailyRunNumber(DAY)).toBe(3);
    expect(dailyRunNumber(NEXT_DAY)).toBe(1);
    vi.setSystemTime(new Date(`${NEXT_DAY}T00:30:00Z`));
    const tomorrow = mount();
    press(() => tomorrow.current.start(setupOf({ seed: daily(1, NEXT_DAY) })));
    expect(dailyRunNumber(NEXT_DAY)).toBe(2);
    expect(stored(DUNGEON_PROGRESS_KEY)).toEqual(expect.objectContaining({ daily: { date: NEXT_DAY, started: 1 } }));
  });
});

describe("R3476000 the kept fight follows the run", () => {
  it("R3476000 abandoning and starting a run drop the kept fight", () => {
    vi.mocked(clearStoredRunFight).mockClear();
    const dungeon = mount();
    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    expect(clearStoredRunFight, "a new run's first fight finds no kept fight").toHaveBeenCalledTimes(1);
    press(() => dungeon.current.abandon());
    expect(clearStoredRunFight, "an abandoned run keeps no fight").toHaveBeenCalledTimes(2);
  });
});

describe("R4733000 a finished fight keeps its result when the player leaves before Continue", () => {
  const WON_FIGHT: RunAction = { type: "fightOver", won: true, hp: 20, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 };
  const LOST_FIGHT: RunAction = { type: "fightOver", won: false, hp: 0, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 };

  // Runs kept before the hold existed: the B19 and R3496000 reload tests above pass with no hold key.

  it("R4733000 a held won report applies on load, once", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    expect(dungeon.current.run?.phase).toEqual({ phase: "fight" });

    press(() => dungeon.current.holdReport(WON_FIGHT));
    expect(stored(DUNGEON_HELD_KEY)).toEqual({ row: 0, col: 1, action: WON_FIGHT });

    // As Continue would, and no fresh fight is dealt.
    const again = reload();
    expect(again.current.run?.phase).toEqual({ phase: "map" });
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toEqual([{ type: "go", col: 1 }, WON_FIGHT]);
    expect(window.localStorage.getItem(DUNGEON_HELD_KEY)).toBeNull();

    const third = reload();
    expect(third.current.run?.phase).toEqual({ phase: "map" });
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toHaveLength(2);
  });

  it("R4733000 a held lost report ends the run as after Continue", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf({ seed: "QWERTY" })));
    press(() => dungeon.current.act({ type: "go", col: 0 }));
    press(() => dungeon.current.holdReport(LOST_FIGHT));

    const again = reload();
    // As after Continue.
    expect(again.current.run?.phase).toEqual({ phase: "dead" });
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_HELD_KEY)).toBeNull();
    expect(readRunHistory()).toEqual([expect.objectContaining({ seed: "QWERTY", won: false })]);

    expect(reload().current.run).toBeNull();
    expect(readRunHistory()).toHaveLength(1);
  });

  it("R4733000 a held report the run refuses is dropped and the fight is dealt fresh", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    press(() => dungeon.current.holdReport(WON_FIGHT));

    // A refused hold is dropped and the run stays on its fight.
    wasmBindings.runReduce.mockReturnValueOnce({ error: "the run is not in a fight" });
    const again = reload();
    expect(again.current.run?.phase).toEqual({ phase: "fight" });
    expect(window.localStorage.getItem(DUNGEON_HELD_KEY)).toBeNull();
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toEqual([{ type: "go", col: 1 }]);
  });

  it("R4733000 Continue clears the hold, so a reload after it applies nothing more", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    press(() => dungeon.current.holdReport(WON_FIGHT));

    expect(press(() => dungeon.current.act(WON_FIGHT))).toBeNull();
    expect(window.localStorage.getItem(DUNGEON_HELD_KEY)).toBeNull();

    const again = reload();
    expect(again.current.run?.phase).toEqual({ phase: "map" });
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toHaveLength(2);
  });
});

describe("the device's storage", () => {
  it("reads nothing from data no version of the store wrote", () => {
    for (const bad of ["not json", "[]", "null", JSON.stringify({ v: 2, unlocks: unlocks(), embers: 9 }), JSON.stringify({ v: 1, unlocks: { level: 0 }, embers: 9 }), JSON.stringify({ v: 1, unlocks: unlocks(), embers: -3 })]) {
      window.localStorage.setItem(DUNGEON_PROGRESS_KEY, bad);
      window.localStorage.setItem(DUNGEON_HISTORY_KEY, bad);
      const dungeon = reload();
      expect(dungeon.current.progress, bad).toEqual({ unlocks: unlocks(), embers: 0 });
      expect(readRunHistory(), bad).toEqual([]);
    }
  });

  it("keeps the history's good records when one is damaged", () => {
    const record = { seed: "QWERTY", daily: false, mode: "sandbox", curses: [], cursePoints: 0, rowReached: 3, won: false, score: 10, embers: 1, timeMs: 5, endedAt: "2026-10-31T10:00:00.000Z", stats: ZERO_STATS };
    window.localStorage.setItem(DUNGEON_HISTORY_KEY, JSON.stringify({ v: 1, runs: [record, { seed: 4 }, null, record] }));

    expect(readRunHistory()).toEqual([record, record]);
  });

  it("plays on where the storage is blocked, and where it is full", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    vi.spyOn(Storage.prototype, "removeItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    const dungeon = mount();
    expect(dungeon.current.progress).toEqual({ unlocks: unlocks(), embers: 0 });

    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    expect(press(() => dungeon.current.act({ type: "go", col: 0 }))).toBeNull();
    expect(press(() => dungeon.current.abandon())).toBeUndefined();

    // Played and settled in memory, if not kept.
    expect(dungeon.current.run).toBeNull();
    expect(readRunHistory()).toHaveLength(1);
  });
});

describe("R7047000 a run the device could not keep", () => {
  function refuse(): void {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
  }

  it("R7047000 a persist the device refuses flags the run unkept and play continues", () => {
    const dungeon = mount();
    refuse();
    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    expect(dungeon.current.run?.seed).toBe("ABCDEF");
    expect(dungeon.current.notice).toBe("runUnkept");

    // An action is refused the same way and still plays.
    expect(press(() => dungeon.current.act({ type: "go", col: 0 }))).toBeNull();
    expect(dungeon.current.notice).toBe("runUnkept");

    // A reload finds nothing, as the notice said.
    window.localStorage.clear();
    const reloaded = reload();
    expect(reloaded.current.run).toBeNull();
    expect(reloaded.current.notice).toBeNull();
  });

  it("R7047000 a persist that lands again clears the notice, and a run's end ends it", () => {
    const dungeon = mount();
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    press(() => dungeon.current.start(setupOf()));
    expect(dungeon.current.notice).toBe("runUnkept");
    spy.mockRestore();

    expect(press(() => dungeon.current.act({ type: "go", col: 0 }))).toBeNull();
    expect(dungeon.current.notice).toBeNull();

    refuse();
    press(() => dungeon.current.abandon());
    expect(dungeon.current.run).toBeNull();
    expect(dungeon.current.notice).toBeNull();
  });

  it("R7047000 a run the clock banks into a refusing device is flagged", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    expect(dungeon.current.notice).toBeNull();
    refuse();
    act(() => {
      setVisibility("hidden");
    });
    expect(dungeon.current.run).not.toBeNull();
    expect(dungeon.current.notice).toBe("runUnkept");
  });

  it("R7047000 working storage raises no notice", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    press(() => dungeon.current.act({ type: "go", col: 0 }));
    expect(dungeon.current.notice).toBeNull();
  });

  // docs/implicit-states.md D17
  it("R7047000 a Continue whose run save the device refuses, the hold taken, clears the hold, so a reload deals the won fight again", () => {
    const won: RunAction = { type: "fightOver", won: true, hp: 20, damageDealt: 5, healingDone: 0, cardsDrawn: 3, turns: 4 };
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    press(() => dungeon.current.holdReport(won));
    expect(stored(DUNGEON_HELD_KEY)).toEqual({ row: 0, col: 1, action: won });

    // The small hold fit; the run's own save, one action longer, does not.
    const real = Storage.prototype.setItem;
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, key: string, value: string) {
      if (key === DUNGEON_RUN_KEY) throw new DOMException("full", "QuotaExceededError");
      real.call(this, key, value);
    });
    expect(press(() => dungeon.current.act(won))).toBeNull();
    expect(dungeon.current.run?.phase).toEqual({ phase: "map" });
    expect(dungeon.current.notice).toBe("runUnkept");
    expect(window.localStorage.getItem(DUNGEON_HELD_KEY), "the hold is cleared although the save was refused").toBeNull();
    // The page closes on the same device, whose pagehide bank is refused too.
    cleanup();
    spy.mockRestore();

    // The device still holds the run on its fight, with nothing held: the won fight is dealt again.
    const again = reload();
    expect(again.current.run?.phase).toEqual({ phase: "fight" });
    expect((stored(DUNGEON_RUN_KEY) as { file: RunFile }).file.log).toEqual([{ type: "go", col: 1 }]);
    expect(again.current.notice).toBeNull();
  });

  // docs/implicit-states.md D18
  it("R7047000 an unkept run is read again from the device when the Dungeon page opens again, and the notice stays", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    refuse();
    expect(press(() => dungeon.current.act({ type: "go", col: 1 }))).toBeNull();
    expect(dungeon.current.run?.phase).toEqual({ phase: "fight" });
    expect(dungeon.current.notice).toBe("runUnkept");

    // Back to Play and into the Dungeon again, with no reload: the device's last kept run replaces the one in memory.
    cleanup();
    const back = mount();
    expect(back.current.run?.phase).toEqual({ phase: "map" });
    expect(back.current.run?.row).toBeNull();
    expect(back.current.trail).toEqual([]);
    expect(back.current.notice).toBe("runUnkept");

    // A run the device never kept is gone the same way, and with it the notice.
    cleanup();
    vi.mocked(Storage.prototype.setItem).mockRestore();
    __resetDungeonForTests();
    window.localStorage.clear();
    const fresh = mount();
    refuse();
    press(() => fresh.current.start(setupOf()));
    expect(fresh.current.notice).toBe("runUnkept");
    cleanup();
    const reopened = mount();
    expect(reopened.current.run).toBeNull();
    expect(reopened.current.notice).toBeNull();
  });
});

describe("R3502000 a run's time is the time it was played", () => {
  it("R3502000 a run played 5 minutes, left 10 hours and played 5 more settles with 10 minutes", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    advance(5 * MINUTE_MS);
    press(() => dungeon.current.act({ type: "go", col: 0 }));
    expect(keptElapsed()).toBe(5 * MINUTE_MS);

    pagehide();
    advance(10 * HOUR_MS);
    const again = reload();
    expect(again.current.elapsedMs).toBe(5 * MINUTE_MS);
    expect(again.current.resumedAt).toBe(Date.now());

    advance(5 * MINUTE_MS);
    press(() => again.current.abandon());
    expect(readRunHistory()[0]?.timeMs).toBe(10 * MINUTE_MS);
  });

  it("R3502000 time while the page is hidden is not counted, and time before a pagehide is", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    advance(2 * MINUTE_MS);
    act(() => {
      setVisibility("hidden");
    });
    expect(keptElapsed()).toBe(2 * MINUTE_MS);
    expect(dungeon.current.elapsedMs).toBe(2 * MINUTE_MS);
    expect(dungeon.current.resumedAt).toBeNull();

    advance(3 * HOUR_MS);
    act(() => {
      setVisibility("visible");
    });
    expect(dungeon.current.elapsedMs).toBe(2 * MINUTE_MS);
    expect(dungeon.current.resumedAt).toBe(Date.now());

    advance(MINUTE_MS);
    pagehide();
    expect(keptElapsed()).toBe(3 * MINUTE_MS);

    advance(HOUR_MS);
    const again = reload();
    press(() => again.current.abandon());
    expect(readRunHistory()[0]?.timeMs).toBe(3 * MINUTE_MS);
  });

  it("R3502000 a page that opens hidden counts nothing until it shows", () => {
    keepRun({ elapsedMs: MINUTE_MS });
    setVisibility("hidden");
    const dungeon = mount();
    expect(dungeon.current.elapsedMs).toBe(MINUTE_MS);
    expect(dungeon.current.resumedAt).toBeNull();

    advance(HOUR_MS);
    act(() => {
      setVisibility("visible");
    });
    expect(dungeon.current.elapsedMs).toBe(MINUTE_MS);
    expect(dungeon.current.resumedAt).toBe(Date.now());
  });

  it("R3502000 a page restored from the back-forward cache runs the clock on", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    advance(MINUTE_MS);
    pagehide();
    expect(dungeon.current.resumedAt).toBeNull();

    advance(HOUR_MS);
    act(() => {
      window.dispatchEvent(new Event("pageshow"));
    });
    expect(dungeon.current.elapsedMs).toBe(MINUTE_MS);
    expect(dungeon.current.resumedAt).toBe(Date.now());
  });

  it("R3502000 leaving the Dungeon page pauses the run's clock", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    advance(2 * MINUTE_MS);
    // Back to Play: the store stays in memory.
    cleanup();
    expect(keptElapsed()).toBe(2 * MINUTE_MS);

    advance(HOUR_MS);
    const back = mount();
    expect(back.current.elapsedMs).toBe(2 * MINUTE_MS);
    expect(back.current.resumedAt).toBe(Date.now());
    advance(MINUTE_MS);
    press(() => back.current.abandon());
    expect(readRunHistory()[0]?.timeMs).toBe(3 * MINUTE_MS);
  });

  it("R3502000 a run kept before its time played was kept starts counting at load", () => {
    keepRun({ startedAt: Date.now() - 20 * HOUR_MS });
    const dungeon = mount();
    expect(dungeon.current.elapsedMs).toBe(0);
    expect(dungeon.current.resumedAt).toBe(Date.now());

    advance(MINUTE_MS);
    press(() => dungeon.current.abandon());
    expect(readRunHistory()[0]?.timeMs).toBe(MINUTE_MS);
  });

  it("R3502000 a kept run whose time played is of a shape nothing wrote is dropped", () => {
    for (const bad of [-5, 1.5, "10", null]) {
      keepRun({ elapsedMs: bad });
      expect(reload().current.run, String(bad)).toBeNull();
      expect(window.localStorage.getItem(DUNGEON_RUN_KEY), String(bad)).toBeNull();
    }
  });

  it("R3502000 the recorded time is floored, and a clock set back never lowers the time played", () => {
    const fresh = mount();
    press(() => fresh.current.start(setupOf()));
    advance(-HOUR_MS);
    press(() => fresh.current.abandon());
    expect(readRunHistory()[0]?.timeMs).toBe(DUNGEON_ELAPSED_MIN_MS);

    advance(HOUR_MS);
    const played = mount();
    press(() => played.current.start(setupOf()));
    advance(5 * MINUTE_MS);
    press(() => played.current.act({ type: "go", col: 0 }));
    advance(-HOUR_MS);
    press(() => played.current.abandon());
    expect(readRunHistory()[1]?.timeMs).toBe(5 * MINUTE_MS);
  });

  it("R3502000 a settled run is not kept again when the page hides", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    wasmBindings.runReduce.mockReturnValue({ state: runState({ phase: { phase: "won" } }) });
    press(() => dungeon.current.act({ type: "fightOver", won: true, hp: 12, damageDealt: 90, healingDone: 4, cardsDrawn: 30, turns: 6 }));
    expect(dungeon.current.run?.phase).toEqual({ phase: "won" });
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();

    act(() => {
      setVisibility("hidden");
    });
    pagehide();
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();
    expect(readRunHistory()).toHaveLength(1);
    expect(reload().current.run).toBeNull();
  });
});

describe("reopening the Dungeon page", () => {
  it("reads the device again, so a run finished in another tab is not written over", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    advance(2 * MINUTE_MS);
    // Back to Play: the store stays in memory and stops listening.
    cleanup();

    // Another tab finishes the run.
    const record = {
      seed: "TAB_A",
      daily: false,
      mode: "sandbox",
      curses: [],
      cursePoints: 0,
      rowReached: 3,
      won: true,
      score: 250,
      embers: 42,
      timeMs: 120_000,
      endedAt: `${DAY}T12:05:00.000Z`,
      stats: ZERO_STATS,
    };
    window.localStorage.removeItem(DUNGEON_RUN_KEY);
    window.localStorage.setItem(
      DUNGEON_PROGRESS_KEY,
      JSON.stringify({ v: 1, unlocks: unlocks({ level: 2 }), embers: 42, daily: null }),
    );
    window.localStorage.setItem(DUNGEON_HISTORY_KEY, JSON.stringify({ v: 1, runs: [record] }));

    const back = mount();
    expect(back.current.run).toBeNull();
    expect(back.current.progress).toEqual({ unlocks: unlocks({ level: 2 }), embers: 42 });
    expect(readRunHistory()).toEqual([record]);

    // Abandoning with no run records nothing and keeps the other tab's values.
    press(() => back.current.abandon());
    expect(stored(DUNGEON_PROGRESS_KEY)).toEqual({ v: 1, unlocks: unlocks({ level: 2 }), embers: 42, daily: null });
    expect(stored(DUNGEON_HISTORY_KEY)).toEqual({ v: 1, runs: [record] });
  });

  it("B20 run history written by another tab is read while the page is closed", () => {
    mount();
    // The page unmounts (Back to Play): the store stays in memory and stops listening.
    cleanup();

    // Another tab finishes a run while no page listens: only the device holds its record.
    const record = {
      seed: "TAB_B",
      daily: false,
      mode: "sandbox",
      curses: [],
      cursePoints: 0,
      rowReached: 3,
      won: true,
      score: 250,
      embers: 42,
      timeMs: 120_000,
      endedAt: `${DAY}T12:05:00.000Z`,
      stats: ZERO_STATS,
    };
    window.localStorage.setItem(DUNGEON_HISTORY_KEY, JSON.stringify({ v: 1, runs: [record] }));

    // The Dungeon stats page reads it with the page still closed.
    expect(readRunHistory()).toEqual([record]);
  });

  it("keeps a finished run this tab still shows when the page opens again", () => {
    const dungeon = mount();
    press(() => dungeon.current.start(setupOf()));
    wasmBindings.runReduce.mockReturnValue({ state: runState({ phase: { phase: "won" } }) });
    press(() => dungeon.current.act({ type: "fightOver", won: true, hp: 12, damageDealt: 90, healingDone: 4, cardsDrawn: 30, turns: 6 }));
    expect(dungeon.current.run?.phase).toEqual({ phase: "won" });
    expect(window.localStorage.getItem(DUNGEON_RUN_KEY)).toBeNull();

    cleanup();
    const back = mount();
    expect(back.current.run?.phase).toEqual({ phase: "won" });

    press(() => back.current.abandon());
    expect(back.current.run).toBeNull();
  });
});

// The reducer here is the real one, so this fails if the run rewords a refusal and zh-CN is left behind.
describe("the run's refusals, in both languages", () => {
  const HAN = /\p{Script=Han}/u;
  const EVENT_ID = "test-event";
  const OPTION = { text: "Pay", maxHp: 0, coins: -30, tickets: 0, card: false, artifact: false };
  const withEvent = (option: Partial<typeof OPTION>): RunContent => ({
    ...CONTENT,
    events: [{ id: EVENT_ID, text: "A stranger asks.", options: [{ ...OPTION, ...option }] }],
  });

  async function onRealRun(state: RunState, content: RunContent): Promise<{ current: Dungeon }> {
    const real = await vi.importActual<typeof import("../wasm/index.ts")>("../wasm/index.ts");
    wasmBindings.runContent.mockImplementation(() => content);
    wasmBindings.runCreate.mockImplementation(() => ({ state }));
    wasmBindings.runReduce.mockImplementation((from, using, action) => real.runReduce(from, using, action));
    const dungeon = mount();
    expect(press(() => dungeon.current.start(setupOf()))).toBeNull();
    return dungeon;
  }

  function said(dungeon: { current: Dungeon }, action: RunAction): string {
    const line = press(() => dungeon.current.act(action));
    if (line === null) throw new Error("the run took an action it should have refused");
    return line.say();
  }

  const shop = (id: string, price: number): RunState["phase"] => ({
    phase: "shop",
    stock: [{ good: { type: "card", id }, price, sold: false }],
  });

  afterEach(() => {
    resetLocaleForTests();
  });

  it("a shop Buy with too few Coins says what it needs and holds, Chinese in zh-CN", async () => {
    const dungeon = await onRealRun(runState({ coins: 30, phase: shop("traininggrounds-001", 50) }), CONTENT);
    expect(said(dungeon, { type: "buy", index: 0 })).toBe("50 Coins needed, 30 held");
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "buy", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).toContain("50");
    expect(zh).toContain("30");
    expect(zh).not.toContain("Coins");
  });

  it("an event option the purse cannot pay says so, Chinese in zh-CN", async () => {
    const dungeon = await onRealRun(
      runState({ coins: 10, phase: { phase: "event", id: EVENT_ID } }),
      withEvent({ coins: -30 }),
    );
    expect(said(dungeon, { type: "choose", index: 0 })).toBe("not enough to pay");
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "choose", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).not.toContain("not enough");
  });

  it("an event option the max HP cannot spare says so, Chinese in zh-CN", async () => {
    const dungeon = await onRealRun(
      runState({ phase: { phase: "event", id: EVENT_ID } }),
      withEvent({ coins: 0, maxHp: -1000 }),
    );
    expect(said(dungeon, { type: "choose", index: 0 })).toBe("not enough max Health");
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "choose", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).not.toContain("not enough");
  });

  it("a Buy into a full deck says the cap, Chinese in zh-CN", async () => {
    const full = Array.from({ length: 60 }, (_, i) => ({ id: `filler-${String(i)}`, radiant: false, buffs: 0 }));
    const dungeon = await onRealRun(
      runState({ coins: 500, deck: full, phase: shop("traininggrounds-001", 50) }),
      CONTENT,
    );
    expect(said(dungeon, { type: "buy", index: 0 })).toBe("the deck is full at 60 cards");
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "buy", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).toContain("60");
    expect(zh).not.toContain("deck is full");
  });

  it("#9310 the boss's own relic is refused by its name, Chinese in zh-CN", async () => {
    const dungeon = await onRealRun(
      runState({ artifacts: [{ id: "war-banner", level: 1 }], phase: { phase: "extractArtifact" } }),
      CONTENT,
    );
    const line = press(() => dungeon.current.act({ type: "extract", index: 0 }));
    expect(line?.say()).toBe("War Banner is a boss's own and cannot be extracted");
    // The same line, worded again after the switch: the name and the sentence are looked up when drawn.
    await setLocale("zh-CN");
    expect(line?.say()).toBe("War Banner是首领专属遗物，无法提取");
  });

  it("#9310 a refusal that names a card shows its name", async () => {
    const id = "traininggrounds-001";
    const dungeon = await onRealRun(
      runState({ deck: [{ id, radiant: true, buffs: 0 }], phase: { phase: "campfire" } }),
      CONTENT,
    );
    const line = press(() => dungeon.current.act({ type: "makeRadiant", index: 0 }));
    expect(line?.say()).toBe("Spikey Steven is Radiant already");
    await setLocale("zh-CN");
    const def = currentCatalog().cards[id];
    if (def === undefined) throw new Error(`the catalog lacks ${id}`);
    expect(readerName(def)).toMatch(HAN);
    expect(line?.say()).toContain(readerName(def));
    expect(line?.say()).not.toContain(id);
  });

  it("#9310 a deck too small to give up a card says so, Chinese in zh-CN", async () => {
    const card = { id: "traininggrounds-001", radiant: false, buffs: 0 };
    const cases = [
      {
        state: runState({ deck: [card], phase: shop("traininggrounds-002", 50) }),
        action: { type: "removeCard", index: 0 },
        english: "no card to remove",
      },
      {
        state: runState({ deck: [card], phase: { phase: "extractCard" } }),
        action: { type: "extract", index: 0 },
        english: "no such card to extract",
      },
      {
        state: runState({ deck: [card, { ...card, id: "traininggrounds-002" }], phase: { phase: "campfire" } }),
        action: { type: "removeCards", indices: [0, 1] },
        english: "no such cards to remove",
      },
    ] as const satisfies readonly { state: RunState; action: RunAction; english: string }[];
    for (const { state, action, english } of cases) {
      await setLocale("en");
      __resetDungeonForTests();
      window.localStorage.clear();
      const dungeon = await onRealRun(state, CONTENT);
      const line = press(() => dungeon.current.act(action));
      expect(line?.say()).toBe(english);
      await setLocale("zh-CN");
      expect(line?.say()).toMatch(HAN);
      expect(line?.say()).not.toContain("no ");
      cleanup();
    }
  });

  it("R9069000 a Buff of a card it cannot change says so, Chinese in zh-CN", async () => {
    const id = "traininggrounds-001";
    const dungeon = await onRealRun(
      runState({ deck: [{ id, radiant: false, buffs: 0 }], phase: { phase: "campfire" } }),
      { ...CONTENT, pool: CONTENT.pool.map((card) => ({ ...card, immutable: card.id === id })) },
    );
    expect(said(dungeon, { type: "buff", index: 0 })).toBe("a Buff can't change this card");
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "buff", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).not.toContain("Buff");
  });

  it("a shop Buff with too few Tickets says what it needs and holds, Chinese in zh-CN", async () => {
    const dungeon = await onRealRun(
      runState({
        tickets: 0,
        deck: [{ id: "traininggrounds-001", radiant: false, buffs: 0 }],
        phase: { phase: "shop", stock: [] },
      }),
      CONTENT,
    );
    const english = said(dungeon, { type: "buff", index: 0 });
    expect(english).toMatch(/^\d+ Tickets needed, 0 held$/);
    await setLocale("zh-CN");
    const zh = said(dungeon, { type: "buff", index: 0 });
    expect(zh).toMatch(HAN);
    expect(zh).toContain(english.split(" ")[0]);
    expect(zh).not.toContain("Tickets");
  });
});
