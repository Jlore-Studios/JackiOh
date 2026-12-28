// `resume.ts` holds only page setup; worker-side logs name hidden AI cards (§9.9, R668; rule 7).
// R768 keeps finished games for replay. No IndexedDB is no save; one that fails to open or read says so
// (R8807000); failed writes never end play, and a lost connection is reopened (R9522000).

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
  // R9522000: set once boot has read every slot. Before that, and after a failed boot, nothing is reopened.
  let booted = false;
  let reopening = false;
  // Whether `db` has been read or has completed a write: one lost before that waits for the next save.
  let proven = false;
  // The slots, and the finished games oldest first, that no completed transaction holds yet.
  const unsaved = new Map<string, { value: PracticeSave | null }>();
  const unkept = new Set<{ replay: PracticeReplay; keep: number }>();

  async function open(): Promise<IDBDatabase> {
    const opening = factory.open(PRACTICE_SAVE_DB, 1);
    opening.onupgradeneeded = () => {
      opening.result.createObjectStore(STORE);
    };
    return request(opening);
  }

  function adopt(connection: IDBDatabase): void {
    db = connection;
    connection.onclose = () => {
      if (db !== connection) return;
      db = null;
      if (proven && (unsaved.size > 0 || unkept.size > 0)) reopen();
    };
  }

  async function boot(): Promise<void> {
    db = await open();
    const stored: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(KEY));
    save = isSave(stored) ? stored : null;
    const fight: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(RUN_FIGHT_KEY));
    runFight = isSave(fight) ? fight : null;
    const assault: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(ASSAULT_FIGHT_KEY));
    assaultFight = isSave(assault) ? assault : null;
    const kept: unknown = await request(db.transaction(STORE, "readonly").objectStore(STORE).get(REPLAYS_KEY));
    replays = keptReplays(kept);
    adopt(db);
    booted = true;
    proven = true;
  }

  const ready = boot().catch(() => {
    unread = true;
    db = null;
    save = null;
    runFight = null;
    assaultFight = null;
    replays = [];
  });

  // A `put` that throws is a full database, not a lost one: its transaction completes empty.
  function putSlot(connection: IDBDatabase, key: string): void {
    const entry = unsaved.get(key);
    if (entry === undefined) return;
    const tx = connection.transaction(STORE, "readwrite");
    try {
      const store = tx.objectStore(STORE);
      if (entry.value === null) store.delete(key);
      else store.put(entry.value, key);
      tx.oncomplete = () => {
        proven = true;
        // A later write of the slot has its own entry, and its own transaction to complete.
        if (unsaved.get(key) === entry) unsaved.delete(key);
      };
    } catch {
      // The slot stays unsaved, and the game goes on.
    }
  }

  function putReplay(connection: IDBDatabase, game: { replay: PracticeReplay; keep: number }): void {
    // R8808000: one transaction reads and writes, so no other tab writes between them. The `put` is
    // issued from the read's own `onsuccess`: after anything else the transaction has closed.
    const tx = connection.transaction(STORE, "readwrite");
    try {
      const store = tx.objectStore(STORE);
      const read = store.get(REPLAYS_KEY);
      read.onsuccess = () => {
        try {
          const stored = keptReplays(read.result);
          store.put(appended(stored, numberedAfter(game.replay, stored), game.keep), REPLAYS_KEY);
          tx.oncomplete = () => {
            proven = true;
            unkept.delete(game);
          };
        } catch {
          // Unkept, as above.
        }
      };
    } catch {
      // Unkept, as above.
    }
  }

  /** R9522000: one at a time. A failure, or a connection lost while writing, waits for the next save. */
  function reopen(): void {
    if (reopening) return;
    reopening = true;
    open().then(
      (connection) => {
        reopening = false;
        adopt(connection);
        proven = false;
        // Only what is unsaved, so another tab's save and a cleared run fight stay as they are. In one
        // synchronous step, so no save falls between the new connection and these writes.
        try {
          for (const key of unsaved.keys()) putSlot(connection, key);
          for (const game of unkept) putReplay(connection, game);
        } catch {
          db = null;
        }
      },
      () => {
        reopening = false;
      },
    );
  }

  // A `transaction()` that throws has lost the connection, and reopening writes what is unsaved.
  function issue(write: (connection: IDBDatabase) => void): void {
    if (!booted) return;
    if (db !== null) {
      try {
        write(db);
        return;
      } catch {
        db = null;
      }
    }
    reopen();
  }

  function writeSlot(key: string, value: PracticeSave | null): void {
    unsaved.set(key, { value });
    issue((connection) => putSlot(connection, key));
  }

  return {
    ready,
    unread: () => unread,
    read: () => save,
    write(next) {
      save = next;
      writeSlot(KEY, next);
    },
    readRunFight: () => runFight,
    writeRunFight(next) {
      runFight = next;
      writeSlot(RUN_FIGHT_KEY, next);
    },
    readAssaultFight: () => assaultFight,
    writeAssaultFight(next) {
      assaultFight = next;
      writeSlot(ASSAULT_FIGHT_KEY, next);
    },
    readReplays: () => replays,
    keepReplay(replay, keep) {
      replays = appended(replays, replay, keep);
      const game = { replay, keep };
      unkept.add(game);
      issue((connection) => putReplay(connection, game));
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
