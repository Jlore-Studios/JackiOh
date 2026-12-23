// `resume.ts` holds only page setup; worker-side logs name hidden AI cards (§9.9, R668; rule 7).
// R768 keeps finished games for replay. No IndexedDB is no save; one that fails to open or read says so
// (R8807000); failed writes never end play.

import type { PracticeReplay } from "../wire/generated/PracticeReplay.ts";
import type { PracticeReplaySetup } from "../wire/generated/PracticeReplaySetup.ts";
import type { PracticeSave } from "../wire/generated/PracticeSave.ts";

/** R668, R767000, R768: a game in progress, a kept game's setup and a kept game, as `crates/shared` writes them (#3099). */
export type { PracticeReplay, PracticeReplaySetup, PracticeSave };

export type PracticeSaveStore = {
  /** Settles once the stored save is read; never rejects. */
  readonly ready: Promise<void>;
  /** R8807000: once `ready`, whether storage was there but did not open or read, so an empty slot is not "no save". */
  unread(): boolean;
  read(): PracticeSave | null;
  write(save: PracticeSave | null): void;
  /** R3476000: the run fight in progress, in its own slot. */
  readRunFight(): PracticeSave | null;
  writeRunFight(save: PracticeSave | null): void;
  /** R4582001: the Infinite Assault fight in progress, in its own slot. */
  readAssaultFight(): PracticeSave | null;
  writeAssaultFight(save: PracticeSave | null): void;
  /** R768: oldest first. */
  readReplays(): readonly PracticeReplay[];
  /** R768, R8808000: adds a finished game and keeps the newest `keep`. */
  keepReplay(replay: PracticeReplay, keep: number): void;
};

export const PRACTICE_SAVE_DB = "jackioh.practice";
const STORE = "save";
const KEY = "game";
const RUN_FIGHT_KEY = "runFight";
const ASSAULT_FIGHT_KEY = "assaultFight";
const REPLAYS_KEY = "replays";

/** Forgets on reload: jsdom, a browser without IndexedDB, and the tests. */
export function memorySaveStore(
  initial: PracticeSave | null = null,
  replays: readonly PracticeReplay[] = [],
  runFight: PracticeSave | null = null,
  assaultFight: PracticeSave | null = null,
): PracticeSaveStore {
  let save = initial;
  let fight = runFight;
  let assault = assaultFight;
  let kept = [...replays];
  return {
    ready: Promise.resolve(),
    unread: () => false,
    read: () => save,
    write: (next) => {
      save = next;
    },
    readRunFight: () => fight,
    writeRunFight: (next) => {
      fight = next;
    },
    readAssaultFight: () => assault,
    writeAssaultFight: (next) => {
      assault = next;
    },
    readReplays: () => kept,
    keepReplay: (replay, keep) => {
      kept = appended(kept, replay, keep);
    },
  };
}

function isSave(value: unknown): value is PracticeSave {
  if (typeof value !== "object" || value === null) return false;
  const save = value as Record<string, unknown>;
  const config = save.config as Record<string, unknown> | null | undefined;
  return (
    typeof save.catalog === "string" &&
    typeof save.hash === "string" &&
    typeof save.aiCursor === "number" &&
    Array.isArray(save.log) &&
    typeof config === "object" &&
    config !== null &&
    typeof config.seed === "string"
  );
}

function isReplay(value: unknown): value is PracticeReplay {
  if (typeof value !== "object" || value === null) return false;
  const replay = value as Record<string, unknown>;
  const config = replay.config as Record<string, unknown> | null | undefined;
  const summary = replay.summary as Record<string, unknown> | null | undefined;
  return (
    typeof replay.catalog === "string" &&
    typeof replay.hash === "string" &&
    Array.isArray(replay.log) &&
    (replay.endSeat === "p1" || replay.endSeat === "p2") &&
    typeof config === "object" &&
    config !== null &&
    typeof config.seed === "string" &&
    typeof summary === "object" &&
    summary !== null &&
    typeof summary.game === "number" &&
    typeof summary.steps === "number" &&
    typeof summary.portraits === "object"
  );
}

/** R768: a stored row's games, the malformed ones dropped. */
function keptReplays(row: unknown): PracticeReplay[] {
  return Array.isArray(row) ? (row as unknown[]).filter(isReplay) : [];
}

function appended(list: readonly PracticeReplay[], replay: PracticeReplay, keep: number): PracticeReplay[] {
  return [...list, replay].slice(-keep);
}

/** R8808000: numbered after the newest stored game; a copy, so the tab's own keeps the machine's number. */
function numberedAfter(replay: PracticeReplay, stored: readonly PracticeReplay[]): PracticeReplay {
  const game = Math.max(replay.summary.game, ...stored.map((kept) => kept.summary.game + 1));
  return { ...replay, summary: { ...replay.summary, game } };
}

function request<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    req.onsuccess = () => {
      resolve(req.result);
    };
    req.onerror = () => {
      reject(req.error ?? new Error("IndexedDB request failed"));
    };
  });
}

/** IndexedDB behind an in-memory copy; writes issued in order, one transaction each. */
export function indexedDbSaveStore(factory: IDBFactory): PracticeSaveStore {
  let save: PracticeSave | null = null;
  // R3476000: read at boot and written per answer.
  let runFight: PracticeSave | null = null;
  // R4582001: the Assault fight's own slot.
  let assaultFight: PracticeSave | null = null;
  let replays: PracticeReplay[] = [];
  let db: IDBDatabase | null = null;
  let unread = false;

  async function boot(): Promise<void> {
    const open = factory.open(PRACTICE_SAVE_DB, 1);
    open.onupgradeneeded = () => {
      open.result.createObjectStore(STORE);
    };
    db = await request(open);
    const stored: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(KEY));
    save = isSave(stored) ? stored : null;
    const fight: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(RUN_FIGHT_KEY));
    runFight = isSave(fight) ? fight : null;
    const assault: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(ASSAULT_FIGHT_KEY));
    assaultFight = isSave(assault) ? assault : null;
    const kept: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(REPLAYS_KEY));
    replays = keptReplays(kept);
  }

  const ready = boot().catch(() => {
    unread = true;
    db = null;
    save = null;
    runFight = null;
    assaultFight = null;
    replays = [];
  });

  return {
    ready,
    unread: () => unread,
    read: () => save,
    write(next) {
      save = next;
      if (db === null) return;
      try {
        const store = db.transaction(STORE, "readwrite").objectStore(STORE);
        if (next === null) store.delete(KEY);
        else store.put(next, KEY);
      } catch {
        // A closed or full database: this answer's save is lost, and the game goes on.
      }
    },
    readRunFight: () => runFight,
    writeRunFight(next) {
      runFight = next;
      if (db === null) return;
      try {
        const store = db.transaction(STORE, "readwrite").objectStore(STORE);
        if (next === null) store.delete(RUN_FIGHT_KEY);
        else store.put(next, RUN_FIGHT_KEY);
      } catch {
        // Lost, as above.
      }
    },
    readAssaultFight: () => assaultFight,
    writeAssaultFight(next) {
      assaultFight = next;
      if (db === null) return;
      try {
        const store = db.transaction(STORE, "readwrite").objectStore(STORE);
        if (next === null) store.delete(ASSAULT_FIGHT_KEY);
        else store.put(next, ASSAULT_FIGHT_KEY);
      } catch {
        // Lost, as above.
      }
    },
    readReplays: () => replays,
    keepReplay(replay, keep) {
      replays = appended(replays, replay, keep);
      if (db === null) return;
      try {
        // R8808000: one transaction reads and writes, so no other tab writes between them. The `put` is
        // issued from the read's own `onsuccess`: after anything else the transaction has closed.
        const store = db.transaction(STORE, "readwrite").objectStore(STORE);
        const read = store.get(REPLAYS_KEY);
        read.onsuccess = () => {
          try {
            const stored = keptReplays(read.result);
            store.put(appended(stored, numberedAfter(replay, stored), keep), REPLAYS_KEY);
          } catch {
            // Lost, as above.
          }
        };
      } catch {
        // Lost, as above.
      }
    },
  };
}

export function defaultSaveStore(): PracticeSaveStore {
  return typeof indexedDB === "undefined" ? memorySaveStore() : indexedDbSaveStore(indexedDB);
}

/** R3476000: forget only the kept run fight, by key, never reading the log (rule 7); nothing there is nothing to forget. */
export function clearStoredRunFight(): void {
  try {
    if (typeof indexedDB === "undefined") return;
    const open = indexedDB.open(PRACTICE_SAVE_DB, 1);
    open.onsuccess = () => {
      let db: IDBDatabase | null = null;
      try {
        db = open.result;
        const tx = db.transaction(STORE, "readwrite");
        tx.oncomplete = () => db?.close();
        tx.onerror = () => db?.close();
        tx.objectStore(STORE).delete(RUN_FIGHT_KEY);
      } catch {
        // No store, or a transaction that would not start: nothing to forget.
        try {
          db?.close();
        } catch {
          // A close that fails leaves nothing behind worth reporting.
        }
      }
    };
  } catch {
    // A database that will not open holds no fight.
  }
}
