// R668, against a minimal IndexedDB fake (`src/test/fakeIndexedDb.ts`; jsdom has none).

import { afterEach, describe, expect, it, vi } from "vitest";

import { fakeIndexedDb, macrotasks, type FakeIndexedDb } from "../test/fakeIndexedDb.ts";
import {
  PRACTICE_SAVE_DB,
  clearStoredRunFight,
  indexedDbSaveStore,
  memorySaveStore,
  type PracticeReplay,
  type PracticeSave,
  type PracticeSaveStore,
} from "./saveStore.ts";

const SAVE: PracticeSave = {
  catalog: "v-test",
  config: { seed: "s1", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } },
  log: [{ type: "endTurn", playerId: "p1", nonce: "h0" }],
  aiCursor: 7,
  hash: "0badc0de",
};

const REPLAY: PracticeReplay = {
  catalog: SAVE.catalog,
  config: SAVE.config,
  log: SAVE.log,
  hash: "0badc0de",
  endSeat: "p1",
  summary: { game: 1, endedAt: 1234, result: "win", turns: 3, steps: 2, portraits: { p1: "vanilla", p2: "gary" } },
};

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("R668 the practice worker's save store", () => {
  it("R668 memory keeps what is written until it is cleared", async () => {
    const store = memorySaveStore();
    await store.ready;
    expect(store.read()).toBeNull();
    store.write(SAVE);
    expect(store.read()).toEqual(SAVE);
    store.write(null);
    expect(store.read()).toBeNull();
  });

  it("R668 IndexedDB: a write outlives the store, and the next store reads it at boot", async () => {
    const idb = fakeIndexedDb();
    const first = indexedDbSaveStore(idb.factory);
    await first.ready;
    expect(idb.opened).toEqual([PRACTICE_SAVE_DB]);
    expect(first.read()).toBeNull();
    first.write({ ...SAVE, hash: "first" });
    first.write(SAVE);
    expect(first.read(), "read is synchronous").toEqual(SAVE);
    await macrotasks();

    const second = indexedDbSaveStore(idb.factory);
    expect(second.read(), "nothing before ready").toBeNull();
    await second.ready;
    expect(second.read(), "the last write wins").toEqual(SAVE);

    second.write(null);
    await macrotasks();
    const third = indexedDbSaveStore(idb.factory);
    await third.ready;
    expect(third.read()).toBeNull();
  });

  it("R668 a malformed row is no save, and a database that will not open is memory only", async () => {
    const idb = fakeIndexedDb();
    const boot = indexedDbSaveStore(idb.factory);
    await boot.ready;
    idb.rows.set("game", { catalog: 3, log: "no" });
    const reread = indexedDbSaveStore(idb.factory);
    await reread.ready;
    expect(reread.read()).toBeNull();

    const blocked = indexedDbSaveStore(fakeIndexedDb({ failOpen: true }).factory);
    await expect(blocked.ready).resolves.toBeUndefined();
    expect(blocked.read()).toBeNull();
    blocked.write(SAVE);
    expect(blocked.read()).toEqual(SAVE);
  });

  it("R8807000 a database that rejects on open or on read says it could not be read; an empty one, a malformed row and memory do not", async () => {
    for (const failing of [{ failOpen: true }, ...["game", "runFight", "assaultFight", "replays"].map((failGet) => ({ failGet }))]) {
      const store = indexedDbSaveStore(fakeIndexedDb(failing).factory);
      await expect(store.ready).resolves.toBeUndefined();
      expect(store.unread(), JSON.stringify(failing)).toBe(true);
      expect(store.read()).toBeNull();
    }

    const idb = fakeIndexedDb();
    const empty = indexedDbSaveStore(idb.factory);
    await empty.ready;
    expect(empty.unread()).toBe(false);
    idb.rows.set("game", { catalog: 3, log: "no" });
    const malformed = indexedDbSaveStore(idb.factory);
    await malformed.ready;
    expect(malformed.unread()).toBe(false);

    const memory = memorySaveStore();
    await memory.ready;
    expect(memory.unread()).toBe(false);
  });
});

describe("R3476000 the run fight's slot is its own", () => {
  const FIGHT: PracticeSave = { ...SAVE, hash: "fight" };

  it("R3476000 the free game and the run fight coexist, and each clear leaves the other", async () => {
    const store = memorySaveStore();
    await store.ready;
    expect(store.readRunFight()).toBeNull();
    store.write(SAVE);
    store.writeRunFight(FIGHT);
    expect(store.read(), "the free game's save").toEqual(SAVE);
    expect(store.readRunFight(), "the run fight's save").toEqual(FIGHT);
    store.write(null);
    expect(store.read()).toBeNull();
    expect(store.readRunFight(), "clearing the free game leaves the fight").toEqual(FIGHT);
    store.write(SAVE);
    store.writeRunFight(null);
    expect(store.readRunFight()).toBeNull();
    expect(store.read(), "clearing the fight leaves the free game").toEqual(SAVE);
  });

  it("R3476000 the run fight outlives the store beside the free game, and clearStoredRunFight deletes only it", async () => {
    const idb = fakeIndexedDb();
    const first = indexedDbSaveStore(idb.factory);
    await first.ready;
    first.write(SAVE);
    first.writeRunFight(FIGHT);
    await macrotasks();

    const second = indexedDbSaveStore(idb.factory);
    await second.ready;
    expect(second.read()).toEqual(SAVE);
    expect(second.readRunFight(), "the fight is read at boot beside the free game").toEqual(FIGHT);

    vi.stubGlobal("indexedDB", idb.factory);
    clearStoredRunFight();
    await macrotasks();
    await macrotasks();
    expect(idb.rows.get("game"), "the free game is untouched").toEqual(SAVE);
    expect(idb.rows.has("runFight"), "only the fight is forgotten").toBe(false);

    const third = indexedDbSaveStore(idb.factory);
    await third.ready;
    expect(third.read()).toEqual(SAVE);
    expect(third.readRunFight()).toBeNull();
  });

  it("R3476000 clearStoredRunFight is a no-op without a database", () => {
    vi.stubGlobal("indexedDB", undefined);
    expect(() => clearStoredRunFight()).not.toThrow();
  });
});

describe("R4582001 the Assault fight's slot is its own", () => {
  const FIGHT: PracticeSave = { ...SAVE, hash: "assault" };

  it("R4582001 the free game, the run fight and the Assault fight coexist, and each clear leaves the others", async () => {
    const store = memorySaveStore();
    await store.ready;
    expect(store.readAssaultFight()).toBeNull();
    store.write(SAVE);
    store.writeRunFight({ ...SAVE, hash: "fight" });
    store.writeAssaultFight(FIGHT);
    expect(store.read(), "the free game's save").toEqual(SAVE);
    expect(store.readRunFight(), "the run fight's save").toEqual({ ...SAVE, hash: "fight" });
    expect(store.readAssaultFight(), "the Assault fight's save").toEqual(FIGHT);
    store.write(null);
    expect(store.read()).toBeNull();
    expect(store.readRunFight(), "clearing the free game leaves the run fight").toEqual({ ...SAVE, hash: "fight" });
    expect(store.readAssaultFight(), "clearing the free game leaves the Assault fight").toEqual(FIGHT);
    store.write(SAVE);
    store.writeRunFight(null);
    expect(store.readRunFight()).toBeNull();
    expect(store.read(), "clearing the run fight leaves the free game").toEqual(SAVE);
    expect(store.readAssaultFight(), "clearing the run fight leaves the Assault fight").toEqual(FIGHT);
    store.writeAssaultFight(null);
    expect(store.readAssaultFight()).toBeNull();
    expect(store.read(), "clearing the Assault fight leaves the free game").toEqual(SAVE);
  });

  it("R4582001 the Assault fight outlives the store beside the others", async () => {
    const idb = fakeIndexedDb();
    const first = indexedDbSaveStore(idb.factory);
    await first.ready;
    first.write(SAVE);
    first.writeRunFight({ ...SAVE, hash: "fight" });
    first.writeAssaultFight(FIGHT);
    await macrotasks();

    const second = indexedDbSaveStore(idb.factory);
    await second.ready;
    expect(second.read()).toEqual(SAVE);
    expect(second.readRunFight()).toEqual({ ...SAVE, hash: "fight" });
    expect(second.readAssaultFight(), "the Assault fight is read at boot beside the others").toEqual(FIGHT);
    expect(idb.rows.get("assaultFight"), "the Assault fight has its own key").toEqual(FIGHT);
  });
});

/** Above the games any test here keeps, unless it says otherwise. */
const KEEP = 10;

/** A finished game as a tab's machine numbers it; `endedAt` tells two of one number apart. */
function finished(game: number, endedAt: number = game): PracticeReplay {
  return { ...REPLAY, summary: { ...REPLAY.summary, game, endedAt } };
}

function numbered(replays: readonly PracticeReplay[]): [number, number][] {
  return replays.map((replay) => [replay.summary.game, replay.summary.endedAt]);
}

/** What a store booted now lists, after every write already issued. */
async function booted(idb: FakeIndexedDb): Promise<[number, number][]> {
  const store = indexedDbSaveStore(idb.factory);
  await store.ready;
  return numbered(store.readReplays());
}

/** Two tabs' stores on one database, both booted before either keeps a game. */
async function twoTabs(): Promise<{ idb: FakeIndexedDb; first: PracticeSaveStore; second: PracticeSaveStore }> {
  const idb = fakeIndexedDb();
  const first = indexedDbSaveStore(idb.factory);
  const second = indexedDbSaveStore(idb.factory);
  await Promise.all([first.ready, second.ready]);
  return { idb, first, second };
}

describe("R8808000 finished games kept from two tabs", () => {
  it("R8808000 IndexedDB: two stores keeping a game at once lose neither, the later one renumbered after the newest", async () => {
    const { idb, first, second } = await twoTabs();
    // Each machine numbers from its own tab's list, so both say 1.
    first.keepReplay(finished(1, 100), KEEP);
    second.keepReplay(finished(1, 200), KEEP);
    expect(await booted(idb)).toEqual([
      [1, 100],
      [2, 200],
    ]);

    // The renumbered tab's machine counts on from its own 1.
    second.keepReplay(finished(2, 300), KEEP);
    expect(await booted(idb)).toEqual([
      [1, 100],
      [2, 200],
      [3, 300],
    ]);
    expect(numbered(first.readReplays()), "each tab keeps the numbers its machine gave").toEqual([[1, 100]]);
    expect(numbered(second.readReplays())).toEqual([
      [1, 200],
      [2, 300],
    ]);
  });

  it("R8808000 the stored list is trimmed to keep, the oldest first, and a late tab's old number is not reused", async () => {
    const { idb, first, second } = await twoTabs();
    for (let game = 1; game <= 4; game += 1) second.keepReplay(finished(game), 3);
    expect(await booted(idb)).toEqual([
      [2, 2],
      [3, 3],
      [4, 4],
    ]);

    // Number 1 is free only because its game was trimmed; the late game is still the newest.
    first.keepReplay(finished(1, 900), 3);
    expect(await booted(idb)).toEqual([
      [3, 3],
      [4, 4],
      [5, 900],
    ]);
    expect(numbered(first.readReplays())).toEqual([[1, 900]]);
  });

  it("R8808000 a malformed stored row is dropped when a game is kept, and the rest stay", async () => {
    const { idb, first } = await twoTabs();
    idb.rows.set("replays", [finished(1), { catalog: 3 }, finished(2)]);
    first.keepReplay(finished(1, 500), KEEP);
    await booted(idb);
    expect(idb.rows.get("replays")).toEqual([finished(1), finished(2), finished(3, 500)]);

    idb.rows.set("replays", "no");
    first.keepReplay(finished(2, 600), KEEP);
    await booted(idb);
    expect(idb.rows.get("replays"), "a row that is no list is an empty one").toEqual([finished(2, 600)]);
  });

  it("R8808000 a write the database refuses keeps the game in memory and throws nothing", async () => {
    const { idb, first } = await twoTabs();
    idb.refusePuts = true;
    first.keepReplay(REPLAY, KEEP);
    expect(first.readReplays()).toEqual([REPLAY]);
    // A throw out of the read's `onsuccess` would be uncaught, which fails the run.
    expect(await booted(idb)).toEqual([]);
  });
});

describe("R768 the finished games beside the save", () => {
  it("R768 memory keeps the finished games it is given and written, apart from the save", async () => {
    const store = memorySaveStore(SAVE, [REPLAY]);
    await store.ready;
    expect(store.readReplays()).toEqual([REPLAY]);
    store.write(null);
    expect(store.readReplays(), "clearing the save leaves the games").toEqual([REPLAY]);
    store.write(SAVE);
    store.keepReplay(finished(2), 2);
    expect(store.readReplays().map((replay) => replay.summary.game)).toEqual([1, 2]);
    expect(store.read(), "writing the games leaves the save").toEqual(SAVE);
    store.keepReplay(finished(3), 2);
    expect(store.readReplays().map((replay) => replay.summary.game), "the oldest goes first").toEqual([2, 3]);
  });

  it("R768 IndexedDB: the finished games outlive the store beside the save, and a malformed row is none", async () => {
    const idb = fakeIndexedDb();
    const first = indexedDbSaveStore(idb.factory);
    await first.ready;
    expect(first.readReplays()).toEqual([]);
    first.write(SAVE);
    first.keepReplay(REPLAY, KEEP);
    expect(first.readReplays(), "read is synchronous").toEqual([REPLAY]);
    await macrotasks();

    const second = indexedDbSaveStore(idb.factory);
    await second.ready;
    expect(second.read()).toEqual(SAVE);
    expect(second.readReplays()).toEqual([REPLAY]);

    idb.rows.set("replays", [REPLAY, { catalog: 3 }]);
    const mixed = indexedDbSaveStore(idb.factory);
    await mixed.ready;
    expect(mixed.readReplays(), "a malformed game is dropped, the rest kept").toEqual([REPLAY]);

    idb.rows.set("replays", "no");
    const wrong = indexedDbSaveStore(idb.factory);
    await wrong.ready;
    expect(wrong.readReplays()).toEqual([]);

    const blocked = indexedDbSaveStore(fakeIndexedDb({ failOpen: true }).factory);
    await blocked.ready;
    blocked.keepReplay(REPLAY, KEEP);
    expect(blocked.readReplays(), "a database that will not open is memory only").toEqual([REPLAY]);
  });
});

/** Long enough for a reopen and the writes it issues. */
async function settled(): Promise<void> {
  for (let i = 0; i < 10; i += 1) await macrotasks();
}

/** A store whose boot is over, on its own database. */
async function oneTab(): Promise<{ idb: FakeIndexedDb; store: PracticeSaveStore }> {
  const idb = fakeIndexedDb();
  const store = indexedDbSaveStore(idb.factory);
  await store.ready;
  return { idb, store };
}

describe("R9522000 a lost connection is reopened", () => {
  const FIGHT: PracticeSave = { ...SAVE, hash: "fight" };
  const ASSAULT: PracticeSave = { ...SAVE, hash: "assault" };
  const LATER: PracticeSave = { ...SAVE, hash: "later" };

  it("R9522000 after the connection closes, the next save reopens the database and a new store reads it", async () => {
    for (const silent of [false, true]) {
      const { idb, store } = await oneTab();
      store.write(SAVE);
      await settled();
      idb.closeConnections({ silent });
      await settled();
      expect(idb.opened, "nothing is unsaved, so nothing is reopened yet").toHaveLength(1);

      store.write(LATER);
      await settled();
      expect(idb.opened, `silent: ${silent}`).toHaveLength(2);
      const next = indexedDbSaveStore(idb.factory);
      await next.ready;
      expect(next.read()).toEqual(LATER);
    }
  });

  it("R9522000 a run fight, an Assault fight and a finished game are kept after a close, and a cleared slot stays cleared", async () => {
    const { idb, store } = await oneTab();
    store.write(SAVE);
    await settled();
    idb.closeConnections();

    store.write(null);
    store.writeRunFight(FIGHT);
    store.writeAssaultFight(ASSAULT);
    store.keepReplay(REPLAY, KEEP);
    await settled();

    const next = indexedDbSaveStore(idb.factory);
    await next.ready;
    expect(next.read()).toBeNull();
    expect(next.readRunFight()).toEqual(FIGHT);
    expect(next.readAssaultFight()).toEqual(ASSAULT);
    expect(next.readReplays()).toEqual([REPLAY]);
  });

  it("R9522000 a write the close aborted is written again without another save", async () => {
    const { idb, store } = await oneTab();
    store.write(SAVE);
    store.keepReplay(REPLAY, KEEP);
    idb.closeConnections();
    expect(idb.rows.size, "both transactions were aborted").toBe(0);
    await settled();
    expect(idb.rows.get("game")).toEqual(SAVE);
    expect(idb.rows.get("replays")).toEqual([REPLAY]);
  });

  it("R9522000 a save made while the reopen is under way is kept, and only one reopen runs", async () => {
    const { idb, store } = await oneTab();
    idb.closeConnections({ silent: true });
    store.write(SAVE);
    store.write(LATER);
    store.writeRunFight(FIGHT);
    store.keepReplay(finished(1), KEEP);
    store.keepReplay(finished(2), KEEP);
    await settled();
    expect(idb.opened).toHaveLength(2);
    expect(idb.rows.get("game")).toEqual(LATER);
    expect(idb.rows.get("runFight")).toEqual(FIGHT);
    expect(idb.rows.get("replays"), "each once, oldest first").toEqual([finished(1), finished(2)]);
  });

  it("R9522000 a database that will not reopen throws nothing, and each later save tries once", async () => {
    const { idb, store } = await oneTab();
    idb.refuseOpens = true;
    idb.closeConnections();
    store.write(SAVE);
    await settled();
    expect(idb.opened).toHaveLength(2);
    expect(store.read(), "play goes on").toEqual(SAVE);
    expect(store.unread()).toBe(false);

    vi.spyOn(idb.factory, "open").mockImplementationOnce(() => {
      throw new Error("no database here");
    });
    expect(() => store.writeRunFight(FIGHT)).not.toThrow();
    await settled();
    store.keepReplay(REPLAY, KEEP);
    await settled();
    expect(idb.opened).toHaveLength(3);
    expect(idb.rows.size).toBe(0);

    idb.refuseOpens = false;
    store.writeAssaultFight(ASSAULT);
    await settled();
    expect(idb.rows.get("game")).toEqual(SAVE);
    expect(idb.rows.get("runFight")).toEqual(FIGHT);
    expect(idb.rows.get("assaultFight")).toEqual(ASSAULT);
    expect(idb.rows.get("replays")).toEqual([REPLAY]);
  });

  it("R9522000 a connection that keeps closing is not reopened in a loop", async () => {
    const { idb, store } = await oneTab();
    store.write(SAVE);
    idb.closeConnections();
    // The reopen has issued its write, and the new connection goes before that completes.
    await macrotasks();
    idb.closeConnections();
    await settled();
    expect(idb.opened).toHaveLength(2);
    expect(idb.rows.has("game")).toBe(false);

    store.writeRunFight(FIGHT);
    await settled();
    expect(idb.opened).toHaveLength(3);
    expect(idb.rows.get("game")).toEqual(SAVE);
    expect(idb.rows.get("runFight")).toEqual(FIGHT);
  });

  it("R9522000 a full database is not reopened", async () => {
    const { idb, store } = await oneTab();
    idb.refusePuts = true;
    store.write(SAVE);
    store.keepReplay(REPLAY, KEEP);
    await settled();
    expect(idb.opened).toHaveLength(1);
    expect(idb.rows.size).toBe(0);

    // What it refused is still unsaved, so a later reopen writes it.
    idb.refusePuts = false;
    idb.closeConnections({ silent: true });
    store.writeRunFight(FIGHT);
    await settled();
    expect(idb.rows.get("game")).toEqual(SAVE);
    expect(idb.rows.get("replays")).toEqual([REPLAY]);
  });

  it("R9522000 a reopen writes only what this page left unsaved", async () => {
    const { idb, store } = await oneTab();
    store.write(SAVE);
    store.writeRunFight(FIGHT);
    store.keepReplay(REPLAY, KEEP);
    await settled();

    // Another tab saves a newer free game, and the page forgets the run fight.
    const other = indexedDbSaveStore(idb.factory);
    await other.ready;
    other.write(LATER);
    vi.stubGlobal("indexedDB", idb.factory);
    clearStoredRunFight();
    await settled();

    idb.closeConnections();
    store.writeAssaultFight(ASSAULT);
    await settled();
    expect(idb.rows.get("game")).toEqual(LATER);
    expect(idb.rows.has("runFight")).toBe(false);
    expect(idb.rows.get("assaultFight")).toEqual(ASSAULT);
    expect(idb.rows.get("replays"), "a kept game is not added again").toEqual([REPLAY]);
  });

  it("R9522000 a reopen leaves the game in play and unread() alone", async () => {
    const { idb, store } = await oneTab();
    store.write(SAVE);
    await settled();
    idb.rows.set("game", LATER);
    idb.closeConnections();
    store.writeRunFight(FIGHT);
    await settled();
    expect(idb.opened).toHaveLength(2);
    expect(store.read()).toEqual(SAVE);
    expect(store.unread()).toBe(false);
  });

  it("R9522000 a database that failed at boot is not opened again", async () => {
    const idb = fakeIndexedDb({ failOpen: true });
    const store = indexedDbSaveStore(idb.factory);
    await store.ready;
    idb.refuseOpens = false;
    store.write(SAVE);
    store.keepReplay(REPLAY, KEEP);
    await settled();
    expect(idb.opened).toHaveLength(1);
    expect(idb.rows.size).toBe(0);
    expect(store.unread()).toBe(true);
  });
});
