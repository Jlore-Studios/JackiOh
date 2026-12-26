// R256: Autosave tests use a fake server, in-memory/broken storage and a manual clock.

import { portraitOrDefault } from "@jackioh/shared";
import { checkImportRoom } from "@jackioh/validator";
import { afterEach, describe, expect, it } from "vitest";

import {
  DECK_AUTOSAVE_DEBOUNCE_MS,
  DECK_AUTOSAVE_RETRY_SECONDS,
  DECK_NAME_MAX_LENGTH,
  DECK_SYNC_ITEMS_MAX,
  MAX_SAVED_DECKS,
  MAX_SAVED_TRIOS,
} from "@jackioh/server-config";
import {
  ApiRequestError,
  ApiUnreachableError,
  type DeckInput,
  type DecksResponse,
  type DeckSyncInput,
  type DeckVersion,
  type SavedDeck,
  type SavedTrio,
  type SendOptions,
  type TrioImportInput,
  type TrioInput,
  type TrioSlots,
} from "../../net/api.ts";
import { settle } from "../../test/settle.ts";
import { fixtureCardId } from "./fixtures.ts";
import { syncByItem, type SyncHandlers } from "./testkit.ts";
import {
  IMPORT_OFFLINE_MESSAGE,
  IMPORT_UNSAVED_MESSAGE,
  OFFLINE_MESSAGE,
  OFFLINE_UNKEPT_MESSAGE,
  RESTORE_OFFLINE_MESSAGE,
  RESTORE_UNSAVED_MESSAGE,
  STALE_CATALOG_MESSAGE,
  UNTITLED_DECK,
  UNTITLED_TRIO,
  browserStorage,
  createDeckStore,
  deckNameForSave,
  mirrorKey,
  parseMirror,
  trioNameForSave,
  type DeckStore,
  type DeckStoreOptions,
  type StorageLike,
  type SyncClock,
} from "./sync.ts";

const PROFILE = "profile-1";
const CATALOG_VERSION = "test-catalog-1";
const RETRY_MS = DECK_AUTOSAVE_RETRY_SECONDS * 1000;
/** When the fake server says a restore was saved (R2100000). */
const RESTORED_AT = 9_000;

// Fakes

type ManualClock = SyncClock & { advance(ms: number): Promise<void>; pending(): number };

function manualClock(start = 1_000): ManualClock {
  let now = start;
  let nextId = 1;
  const timers = new Map<number, { at: number; run: () => void }>();
  return {
    now: () => now,
    setTimeout(run, ms) {
      const id = nextId;
      nextId += 1;
      timers.set(id, { at: now + ms, run });
      return id;
    },
    clearTimeout(handle) {
      timers.delete(handle as number);
    },
    pending: () => timers.size,
    async advance(ms) {
      const target = now + ms;
      for (;;) {
        let due: [number, { at: number; run: () => void }] | null = null;
        for (const entry of timers) {
          if (entry[1].at <= target && (due === null || entry[1].at < due[1].at)) due = entry;
        }
        if (due === null) break;
        timers.delete(due[0]);
        now = due[1].at;
        due[1].run();
        await settle({ macrotasks: 5, ticks: 0, act: false });
      }
      now = target;
      await settle({ macrotasks: 5, ticks: 0, act: false });
    },
  };
}

function memoryStorage(): StorageLike & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, value);
    },
    removeItem: (key) => {
      data.delete(key);
    },
  };
}

function brokenStorage(): StorageLike {
  const refuse = (): never => {
    throw new Error("SecurityError: storage is disabled");
  };
  return { getItem: refuse, setItem: refuse, removeItem: refuse };
}

type Call = {
  op: "putDeck" | "deleteDeck" | "putTrio" | "deleteTrio" | "importTrio" | "getDeckVersions" | "restoreDeckVersion";
  id: string;
  body?: DeckInput | TrioInput | TrioImportInput;
  versionId?: string;
  /** R2119000, R9031000: sent with `keepalive`, to outlive the page. */
  keepalive?: true;
};

function notFound(what: "deck" | "version"): ApiRequestError {
  return new ApiRequestError(404, { code: "not_found", message: `There is no such ${what}.` });
}

function sentWith(options: SendOptions | undefined): { keepalive?: true } {
  return options?.keepalive === true ? { keepalive: true } : {};
}

/** The server's refusal of a new deck or trio at its cap (R250), in its words. */
function atCap(what: "decks" | "trios", cap: number): ApiRequestError {
  const message = `You can keep ${String(cap)} ${what} at most; delete one to save another.`;
  return new ApiRequestError(409, { code: "conflict", message, details: { limit: cap } });
}

/** Mirrors deck/trio refusals from `crates/server/src/api/decks.rs`; `caps` are the account's (R250). */
function fakeServer(caps: { decks: number; trios: number } = { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS }) {
  const decks = new Map<string, DeckInput>();
  const trios = new Map<string, TrioInput>();
  /** R2100000: each deck's kept versions, newest first, as a test seeds them (a save keeps none here). */
  const versions = new Map<string, DeckVersion[]>();
  const calls: Call[] = [];
  /** R3212001: each sync's body, as sent. */
  const batches: DeckSyncInput[] = [];
  const state = {
    offline: false,
    refusals: new Map<string, ApiRequestError>(),
    hold: null as null | { release: () => void; wait: Promise<void> },
  };

  async function gate(call: Call): Promise<void> {
    calls.push(call);
    if (state.hold !== null) await state.hold.wait;
    if (state.offline) throw new ApiUnreachableError(new TypeError("Failed to fetch"));
    const refusal = state.refusals.get(call.id);
    if (refusal !== undefined) throw refusal;
  }

  const routes: SyncHandlers = {
    async putDeck(id: string, input: DeckInput, options?: SendOptions) {
      await gate({ op: "putDeck", id, body: input, ...sentWith(options) });
      if (!decks.has(id) && decks.size >= caps.decks) throw atCap("decks", caps.decks);
      decks.set(id, input);
      return { deck: { id } };
    },
    async deleteDeck(id: string, options?: SendOptions) {
      await gate({ op: "deleteDeck", id, ...sentWith(options) });
      const deleted = decks.delete(id);
      for (const [trioId, trio] of trios) {
        trios.set(trioId, { ...trio, deckIds: trio.deckIds.map((slot) => (slot === id ? null : slot)) as TrioSlots });
      }
      return { deleted };
    },
    async putTrio(id: string, input: TrioInput, options?: SendOptions) {
      await gate({ op: "putTrio", id, body: input, ...sentWith(options) });
      if (input.deckIds.some((deckId) => deckId !== null && !decks.has(deckId))) {
        throw new ApiRequestError(409, {
          code: "conflict",
          message: "That trio names a deck that is not saved.",
          details: { unknownDeck: true },
        });
      }
      if (!trios.has(id) && trios.size >= caps.trios) throw atCap("trios", caps.trios);
      trios.set(id, input);
      return { trio: { id } };
    },
    async deleteTrio(id: string, options?: SendOptions) {
      await gate({ op: "deleteTrio", id, ...sentWith(options) });
      return { deleted: trios.delete(id) };
    },
  };

  const api = {
    /** R3212001: one request, each item as its own route would answer it. */
    syncDecks(input: DeckSyncInput, options?: SendOptions) {
      batches.push(input);
      return syncByItem(routes, input, options);
    },
    /** R341: import is all-or-nothing under the server caps. */
    async importTrio(input: TrioImportInput) {
      await gate({ op: "importTrio", id: input.trio.id, body: input });
      const adding = input.slots.filter((deck) => deck !== null && !decks.has(deck.id)).length;
      if (decks.size + adding > MAX_SAVED_DECKS || (!trios.has(input.trio.id) && trios.size >= MAX_SAVED_TRIOS)) {
        throw new ApiRequestError(409, { code: "conflict", message: "No room. Nothing was imported." });
      }
      for (const deck of input.slots) {
        if (deck !== null) decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: input.catalogVersion });
      }
      trios.set(input.trio.id, { name: input.trio.name, deckIds: input.slots.map((deck) => deck?.id ?? null) as TrioSlots });
      return {
        decks: input.slots
          .filter((deck) => deck !== null)
          .map((deck) => savedDeck(deck.id, deck.name, [...deck.cards], 5_000)),
        trio: savedTrio(input.trio.id, input.trio.name, input.slots.map((deck) => deck?.id ?? null) as TrioSlots, 5_000),
      };
    },
    async getDeckVersions(id: string) {
      await gate({ op: "getDeckVersions", id });
      if (!decks.has(id)) throw notFound("deck");
      return { versions: versions.get(id) ?? [] };
    },
    /** R2100000: the version's name and cards become the deck's, its portrait kept, and a new version heads the list. */
    async restoreDeckVersion(id: string, versionId: string, catalogVersion: string) {
      await gate({ op: "restoreDeckVersion", id, versionId });
      const deck = decks.get(id);
      if (deck === undefined) throw notFound("deck");
      const kept = versions.get(id) ?? [];
      const version = kept.find((entry) => entry.id === versionId);
      if (version === undefined) throw notFound("version");
      decks.set(id, { ...deck, name: version.name, cards: [...version.cards], catalogVersion });
      const listed = [{ ...version, id: `${versionId}-restored`, savedAt: RESTORED_AT }, ...kept];
      versions.set(id, listed);
      const saved = { ...savedDeck(id, version.name, [...version.cards], 1), portrait: deck.portrait ?? null, updatedAt: RESTORED_AT };
      return { deck: saved, versions: listed };
    },
  };

  function holdRequests(): () => void {
    let release = (): void => {};
    const wait = new Promise<void>((resolve) => {
      release = resolve;
    });
    state.hold = { release, wait };
    return () => {
      state.hold = null;
      release();
    };
  }

  return { api, calls, batches, decks, trios, versions, state, holdRequests };
}

function savedDeck(id: string, name: string, cards: string[], createdAt: number): SavedDeck {
  return { id, name, cards, catalogVersion: CATALOG_VERSION, portrait: null, createdAt, updatedAt: createdAt };
}

function savedTrio(id: string, name: string, deckIds: TrioSlots, createdAt: number): SavedTrio {
  return { id, name, deckIds, createdAt, updatedAt: createdAt };
}

function response(decks: SavedDeck[] = [], trios: SavedTrio[] = []): DecksResponse {
  return {
    catalogVersion: CATALOG_VERSION,
    decks,
    trios,
    limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
  };
}

let minted = 0;
function mint(): string {
  minted += 1;
  return `00000000-0000-4000-8000-${String(minted).padStart(12, "0")}`;
}

const stores: DeckStore[] = [];

/** The page going hidden, then jsdom's own visibility again. */
async function hidePage(): Promise<void> {
  const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
  try {
    document.dispatchEvent(new Event("visibilitychange"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
  } finally {
    if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
    else Object.defineProperty(document, "visibilityState", visibility);
  }
}

function open(overrides: Partial<DeckStoreOptions> & Pick<DeckStoreOptions, "api">): DeckStore {
  const store = createDeckStore({
    profileId: PROFILE,
    catalogVersion: CATALOG_VERSION,
    server: response(),
    storage: memoryStorage(),
    clock: manualClock(),
    newId: mint,
    ...overrides,
  });
  stores.push(store);
  return store;
}

afterEach(() => {
  for (const store of stores.splice(0)) store.stop();
});

// Saving

describe("the debounced save", () => {
  it("R256 an edit is saved by one PUT once the debounce has passed, and not before", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS - 1);
    expect(server.calls).toEqual([]);
    expect(store.getSnapshot().status.state).toBe("saving");

    await clock.advance(1);
    expect(server.calls.map((call) => `${call.op} ${call.id}`)).toEqual([`putDeck ${id}`]);
    expect(store.getSnapshot().status.state).toBe("saved");
    expect(store.getSnapshot().unsynced.has(id)).toBe(false);
  });

  it("R256 quick edits coalesce into one PUT carrying the last state", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS / 2);
    store.updateDeck(id, { cards: [fixtureCardId(1)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS / 2);
    store.updateDeck(id, { cards: [fixtureCardId(1), fixtureCardId(2)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.calls).toHaveLength(1);
    expect(server.decks.get(id)?.cards).toEqual([fixtureCardId(1), fixtureCardId(2)]);
  });

  it("R256 the PUT sends the cleaned name, the cards and the catalog version", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "  Big   Tempo  " }) ?? "";
    store.updateDeck(id, { cards: [fixtureCardId(3), fixtureCardId(1)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.decks.get(id)).toEqual({
      name: "Big Tempo",
      cards: [fixtureCardId(3), fixtureCardId(1)],
      catalogVersion: CATALOG_VERSION,
      // D5: Portrait saves with the deck; no selection sends null.
      portrait: null,
    });
    // The draft retains input; only the saved name is normalized.
    expect(store.getSnapshot().decks[0]?.name).toBe("  Big   Tempo  ");
  });

  it("R256 an edit that changes nothing sends nothing", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock, server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]) });
    store.updateDeck("d1", { name: "Aggro", cards: [fixtureCardId(1)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS * 2);
    expect(server.calls).toEqual([]);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 an edit made while its PUT is in flight stays unsaved and goes again", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const release = server.holdRequests();
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls).toHaveLength(1);

    store.updateDeck(id, { cards: [fixtureCardId(7)] });
    release();
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(store.getSnapshot().unsynced.has(id), "the confirmation was for the older revision").toBe(true);

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)?.cards).toEqual([fixtureCardId(7)]);
    expect(store.getSnapshot().unsynced.has(id)).toBe(false);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 pagehide saves at once, without waiting for the debounce", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    store.start();
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    window.dispatchEvent(new Event("pagehide"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.calls.map((call) => call.id)).toEqual([id]);
  });

  it("R256 a page going hidden saves at once", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    store.start();
    store.createDeck({ name: "Aggro" });
    await hidePage();
    expect(server.calls).toHaveLength(1);
  });

  it("R9031000 an edit followed at once by pagehide, or by the page going hidden, is sent with keepalive", async () => {
    const server = fakeServer();
    const store = open({ api: server.api });
    store.start();
    const first = store.createDeck({ name: "Aggro" }) ?? "";
    window.dispatchEvent(new Event("pagehide"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.calls.map((call) => [call.id, call.keepalive])).toEqual([[first, true]]);

    store.updateDeck(first, { cards: [fixtureCardId(1)] });
    await hidePage();
    expect(server.calls.map((call) => [call.id, call.keepalive])).toEqual([
      [first, true],
      [first, true],
    ]);
  });

  it("R9031000 a save already out when the page hides was itself sent with keepalive", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    store.start();
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const release = server.holdRequests();
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    window.dispatchEvent(new Event("pagehide"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.calls.map((call) => [call.id, call.keepalive])).toEqual([[id, true]]);

    release();
    await settle({ macrotasks: 5, ticks: 0, act: false });
  });

  it("R9031000 a retry and a deletion go with keepalive too", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock, server: response([savedDeck("d1", "Aggro", [], 1)]) });
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro v2" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    server.state.offline = false;
    await clock.advance(RETRY_MS);
    store.deleteDeck("d1");
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.calls.map((call) => [call.op, call.keepalive])).toEqual([
      ["putDeck", true],
      ["putDeck", true],
      ["deleteDeck", true],
    ]);
  });

  it("R256 createDeck and createTrio return null at the caps", () => {
    const server = fakeServer();
    const store = open({ api: server.api });
    for (let index = 0; index < MAX_SAVED_DECKS; index += 1) {
      expect(store.createDeck({ name: `Deck ${String(index)}` })).not.toBeNull();
    }
    expect(store.createDeck({ name: "One too many" })).toBeNull();
    expect(store.getSnapshot().decks).toHaveLength(MAX_SAVED_DECKS);
    for (let index = 0; index < MAX_SAVED_TRIOS; index += 1) {
      expect(store.createTrio({ name: `Trio ${String(index)}` })).not.toBeNull();
    }
    expect(store.createTrio({ name: "One too many" })).toBeNull();
  });
});

// Offline, and the next visit

describe("offline", () => {
  it("R256 a failed transport shows offline, keeps the draft in the mirror, and a new visit restores and saves it", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const first = open({
      api: server.api,
      clock,
      storage,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    server.state.offline = true;
    first.updateDeck("d1", { name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(first.getSnapshot().status.state).toBe("offline");
    const mirrored = storage.data.get(mirrorKey(PROFILE)) ?? "";
    expect(mirrored).toContain("Aggro v2");

    first.stop();
    server.state.offline = false;
    server.calls.length = 0;
    const secondClock = manualClock();
    const second = open({
      api: server.api,
      clock: secondClock,
      storage,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    expect(second.getSnapshot().decks[0]).toMatchObject({ name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    expect(second.getSnapshot().unsynced.has("d1")).toBe(true);

    await secondClock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")).toMatchObject({ name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    expect(second.getSnapshot().status.state).toBe("saved");
  });

  it("R256 an offline save is tried again after the retry delay", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    server.state.offline = true;
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status.state).toBe("offline");

    server.state.offline = false;
    await clock.advance(RETRY_MS - 1);
    expect(server.decks.has(id)).toBe(false);
    await clock.advance(1);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 coming back online saves at once", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    store.start();
    server.state.offline = true;
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    server.state.offline = false;
    window.dispatchEvent(new Event("online"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.decks.has(id)).toBe(true);
  });

  it("R256 a deck made offline and never saved survives the next visit", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const first = open({ api: server.api, clock, storage });
    server.state.offline = true;
    const id = first.createDeck({ name: "Made on the train", cards: [fixtureCardId(4)] }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    first.stop();
    await settle({ macrotasks: 5, ticks: 0, act: false });

    const second = open({ api: server.api, clock: manualClock(), storage });
    expect(second.getSnapshot().decks.map((deck) => deck.id)).toEqual([id]);
  });

  it("R256 offline with storage missing says the changes will be lost on reload", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      storage: null,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_UNKEPT_MESSAGE });
    expect(store.getSnapshot().status.message ?? "").toContain("reload will lose them");
    expect(store.getSnapshot().status.message ?? "").not.toContain("kept on this device");
  });

  it("R256 offline with a refusing storage says the changes will be lost on reload", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const refusing: StorageLike = {
      getItem: () => null,
      setItem: () => {
        throw new Error("SecurityError: storage is disabled");
      },
      removeItem: () => {},
    };
    const store = open({
      api: server.api,
      clock,
      storage: refusing,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_UNKEPT_MESSAGE });
    expect(store.getSnapshot().status.message ?? "").toContain("reload will lose them");
    expect(store.getSnapshot().status.message ?? "").not.toContain("kept on this device");
  });

  it("R256 offline with working storage still says the edit is kept on this device", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      storage,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro v2", cards: [fixtureCardId(1), fixtureCardId(2)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status.state).toBe("offline");
    expect(store.getSnapshot().status.message).toBe(OFFLINE_MESSAGE);
  });

  // docs/implicit-states.md X16
  it("R256 offline, the status line follows the mirror's latest write: refused, then kept again, then refused", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const kept = memoryStorage();
    let refusing = true;
    const flaky: StorageLike = {
      getItem: (key) => kept.getItem(key),
      setItem: (key, value) => {
        if (refusing) throw new Error("QuotaExceededError: the storage is full");
        kept.setItem(key, value);
      },
      removeItem: (key) => {
        kept.removeItem(key);
      },
    };
    const store = open({
      api: server.api,
      clock,
      storage: flaky,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro v2" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_UNKEPT_MESSAGE });

    // Room freed up: the next edit's mirror write is kept, and the line says so at once.
    refusing = false;
    store.updateDeck("d1", { name: "Aggro v3" });
    expect(kept.data.get(mirrorKey(PROFILE)) ?? "").toContain("Aggro v3");
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_MESSAGE });

    // Full again: the edit after that is in memory alone.
    refusing = true;
    store.updateDeck("d1", { name: "Aggro v4" });
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_UNKEPT_MESSAGE });
    expect(kept.data.get(mirrorKey(PROFILE)) ?? "").not.toContain("Aggro v4");
  });
});

// The merge

describe("merging the mirror over the server", () => {
  it("R256 a server item the mirror does not know is taken, and a clean local one the server lacks is dropped", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const first = open({ api: server.api, clock, storage, server: response([savedDeck("gone", "Deleted elsewhere", [], 1)]) });
    expect(first.getSnapshot().decks.map((deck) => deck.id)).toEqual(["gone"]);
    first.stop();

    const second = open({
      api: server.api,
      clock: manualClock(),
      storage,
      server: response([savedDeck("new", "Made on another device", [fixtureCardId(9)], 2)]),
    });
    expect(second.getSnapshot().decks.map((deck) => deck.id)).toEqual(["new"]);
    expect(second.getSnapshot().status.state).toBe("saved");
  });

  it("R256 a malformed mirror is ignored", () => {
    const server = fakeServer();
    for (const raw of ["{", "null", "[]", '{"v":1,"decks":"nope"}', '{"v":99,"decks":[]}', '{"v":1,"decks":[{"item":{"id":7}}]}']) {
      const storage = memoryStorage();
      storage.setItem(mirrorKey(PROFILE), raw);
      const store = open({ api: server.api, storage, server: response([savedDeck("d1", "Aggro", [], 1)]) });
      expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d1"]);
    }
  });

  it("R256 a mirror naming one unsaved deck or trio twice restores it once, and saves it once", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const deck = { id: "dup-deck", name: "Twice", cards: [fixtureCardId(3)], createdAt: 5, updatedAt: 5 };
    const trio = { id: "dup-trio", name: "Twice", deckIds: ["dup-deck", null, null], createdAt: 6, updatedAt: 6 };
    storage.setItem(
      mirrorKey(PROFILE),
      JSON.stringify({
        v: 1,
        decks: [
          { item: deck, dirty: true },
          { item: { ...deck, name: "Twice, again" }, dirty: true },
        ],
        trios: [
          { item: trio, dirty: true },
          { item: trio, dirty: true },
        ],
        deletedDecks: [],
        deletedTrios: [],
      }),
    );
    const clock = manualClock();
    const store = open({ api: server.api, clock, storage });
    expect(store.getSnapshot().decks.map((item) => item.id)).toEqual(["dup-deck"]);
    expect(store.getSnapshot().trios.map((item) => item.id)).toEqual(["dup-trio"]);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls.filter((call) => call.op === "putDeck").map((call) => call.id)).toEqual(["dup-deck"]);
    expect(server.calls.filter((call) => call.op === "putTrio").map((call) => call.id)).toEqual(["dup-trio"]);
  });

  it("R256 a deletion made offline stays deleted on the next visit, and is sent", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const initial = response([savedDeck("d1", "Aggro", [], 1)]);
    const first = open({ api: server.api, clock, storage, server: initial });
    server.state.offline = true;
    first.deleteDeck("d1");
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    first.stop();
    await settle({ macrotasks: 5, ticks: 0, act: false });

    server.state.offline = false;
    const secondClock = manualClock();
    const second = open({ api: server.api, clock: secondClock, storage, server: initial });
    expect(second.getSnapshot().decks).toEqual([]);
    await secondClock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls.some((call) => call.op === "deleteDeck" && call.id === "d1")).toBe(true);
  });

  it("R256 storage that throws on every access leaves a working store that still saves", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock, storage: brokenStorage() });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    store.updateDeck(id, { cards: [fixtureCardId(1)] });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)?.cards).toEqual([fixtureCardId(1)]);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 browserStorage is null where reading localStorage throws", () => {
    const descriptor = Object.getOwnPropertyDescriptor(window, "localStorage");
    Object.defineProperty(window, "localStorage", {
      configurable: true,
      get: () => {
        throw new Error("SecurityError");
      },
    });
    try {
      expect(browserStorage()).toBeNull();
    } finally {
      if (descriptor !== undefined) Object.defineProperty(window, "localStorage", descriptor);
    }
  });
});

// Deletes, trios and refusals

describe("deletes and trios", () => {
  it("R256 a trio naming a new deck is sent after the deck has landed", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const deck = store.createDeck({ name: "Aggro" }) ?? "";
    const trio = store.createTrio({ name: "Ladder", deckIds: [deck, null, null] }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.calls.map((call) => `${call.op} ${call.id}`)).toEqual([`putDeck ${deck}`, `putTrio ${trio}`]);
    expect(server.trios.get(trio)?.deckIds).toEqual([deck, null, null]);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 deleting a deck empties the trio slot naming it, and the DELETE goes after the PUTs", async () => {
    const server = fakeServer();
    for (const id of ["d1", "d2"]) server.decks.set(id, { name: id, cards: [], catalogVersion: CATALOG_VERSION });
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      server: response(
        [savedDeck("d1", "Aggro", [], 1), savedDeck("d2", "Control", [], 2)],
        [savedTrio("t1", "Ladder", ["d1", "d2", null], 3)],
      ),
    });
    store.deleteDeck("d1");
    expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d2"]);
    expect(store.getSnapshot().trios[0]?.deckIds).toEqual([null, "d2", null]);

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls.map((call) => `${call.op} ${call.id}`)).toEqual(["putTrio t1", "deleteDeck d1"]);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 deleting a trio sends its DELETE", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock, server: response([], [savedTrio("t1", "Ladder", [null, null, null], 1)]) });
    store.deleteTrio("t1");
    expect(store.getSnapshot().trios).toEqual([]);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls.map((call) => `${call.op} ${call.id}`)).toEqual(["deleteTrio t1"]);
  });

  it("R256 a trio refused for an unsaved deck waits for that deck, and lands once the deck does", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const deck = store.createDeck({ name: "Aggro" }) ?? "";
    const trio = store.createTrio({ name: "Ladder", deckIds: [null, deck, null] }) ?? "";
    server.state.refusals.set(deck, new ApiRequestError(400, { code: "bad_request", message: "That deck was refused." }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(store.getSnapshot().refused.get(deck)).toBe("That deck was refused.");
    expect(store.getSnapshot().refused.has(trio), "waiting on its deck, not refused").toBe(false);
    expect(store.getSnapshot().unsynced.has(trio)).toBe(true);

    server.state.refusals.delete(deck);
    store.updateDeck(deck, { name: "Aggro, fixed" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.trios.get(trio)?.deckIds).toEqual([null, deck, null]);
    expect(store.getSnapshot().unsynced.size).toBe(0);
    expect(store.getSnapshot().status.state).toBe("saved");
  });
});

describe("a held deletion (R2119000)", () => {
  function seeded(decks: SavedDeck[], trios: SavedTrio[] = []) {
    const server = fakeServer();
    for (const deck of decks) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    for (const trio of trios) server.trios.set(trio.id, { name: trio.name, deckIds: trio.deckIds });
    const clock = manualClock();
    const store = open({ api: server.api, clock, server: response(decks, trios) });
    return { server, clock, store };
  }

  it("R2119000 a hidden deck is listed nowhere and never saved, its trio slots read empty, and unhide brings both back", async () => {
    const { server, clock, store } = seeded(
      [savedDeck("d1", "Aggro", [], 1), savedDeck("d2", "Control", [], 2)],
      [savedTrio("t1", "Ladder", ["d1", "d2", null], 3)],
    );
    store.updateDeck("d1", { name: "Aggro 2" });
    store.hide("deck", "d1");
    const hidden = store.getSnapshot();
    expect(hidden.decks.map((deck) => deck.id)).toEqual(["d2"]);
    expect(hidden.trios[0]?.deckIds).toEqual([null, "d2", null]);
    expect(hidden.held).toEqual({ kind: "deck", id: "d1" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS * 2);
    expect(server.calls, "the unsaved rename waits with its deck").toEqual([]);
    expect(store.getSnapshot().status.state).toBe("saved");

    store.unhide();
    const back = store.getSnapshot();
    expect(back.decks.map((deck) => deck.id)).toEqual(["d1", "d2"]);
    expect(back.trios[0]?.deckIds).toEqual(["d1", "d2", null]);
    expect(back.held).toBeNull();
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls.map((call) => `${call.op} ${call.id}`)).toEqual(["putDeck d1"]);
    expect(server.decks.get("d1")?.name).toBe("Aggro 2");
  });

  it("R2119000 a trio edited while a deck is hidden keeps the hidden deck's slot", async () => {
    const { server, clock, store } = seeded(
      [savedDeck("d1", "Aggro", [], 1), savedDeck("d2", "Control", [], 2), savedDeck("d3", "Midrange", [], 3)],
      [savedTrio("t1", "Ladder", ["d1", "d2", null], 4)],
    );
    store.hide("deck", "d1");
    const shown = store.getSnapshot().trios[0]?.deckIds ?? [null, null, null];
    store.updateTrio("t1", { deckIds: [shown[0], shown[1], "d3"] });
    expect(store.getSnapshot().trios[0]?.deckIds).toEqual([null, "d2", "d3"]);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.trios.get("t1")?.deckIds).toEqual(["d1", "d2", "d3"]);

    store.unhide();
    expect(store.getSnapshot().trios[0]?.deckIds).toEqual(["d1", "d2", "d3"]);
  });

  it("R2119000 a flush made as the page hides sends its deletions with keepalive", async () => {
    const { server, store } = seeded([savedDeck("d1", "Aggro", [], 1)], [savedTrio("t1", "Ladder", ["d1", null, null], 2)]);
    store.start();
    store.deleteDeck("d1");
    store.deleteTrio("t1");
    window.dispatchEvent(new Event("pagehide"));
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.calls).toEqual([
      { op: "deleteTrio", id: "t1", keepalive: true },
      { op: "deleteDeck", id: "d1", keepalive: true },
    ]);
  });

  it("R2119000 a refused deletion puts the deck back in the server's words, and a transport failure keeps it deleted and tries again", async () => {
    const { server, clock, store } = seeded([savedDeck("d1", "Aggro", [], 1), savedDeck("d2", "Control", [], 2)]);
    const message = "This account can't change its decks.";
    server.state.refusals.set("d1", new ApiRequestError(403, { code: "forbidden", message }));
    store.deleteDeck("d1");
    expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d2"]);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().decks.map((deck) => deck.id), "back in its place").toEqual(["d1", "d2"]);
    expect(store.getSnapshot().refused.get("d1")).toBe(message);
    expect(store.getSnapshot().status).toEqual({ state: "error", message });

    server.state.offline = true;
    store.deleteDeck("d2");
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status.state).toBe("offline");
    expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d1"]);
    server.state.offline = false;
    await clock.advance(RETRY_MS);
    expect(server.decks.has("d2")).toBe(false);
    expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d1"]);
  });
});

describe("refusals", () => {
  it("R256 a refusal shows the server's message, is not retried, and goes again once the deck is edited", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const message = "You already have 10 decks. Delete one first.";
    server.state.refusals.set(id, new ApiRequestError(409, { code: "conflict", message, details: { limit: MAX_SAVED_DECKS } }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(store.getSnapshot().status).toEqual({ state: "error", message });
    expect(store.getSnapshot().refused.get(id)).toBe(message);
    const sent = server.calls.length;
    await clock.advance(RETRY_MS * 3);
    expect(server.calls.length, "a refused body is not sent again unchanged").toBe(sent);

    server.state.refusals.delete(id);
    store.updateDeck(id, { name: "Aggro 2" });
    expect(store.getSnapshot().refused.has(id)).toBe(false);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)?.name).toBe("Aggro 2");
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R256 a server error is shown and tried again after the retry delay", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    server.state.refusals.set(id, new ApiRequestError(503, { code: "unavailable", message: "The server is waking up." }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "error", message: "The server is waking up." });

    server.state.refusals.delete(id);
    await clock.advance(RETRY_MS);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R192 a rate limit's stated wait holds the next pass back", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const message = "Slow down.";
    const wait = RETRY_MS * 4;
    server.state.refusals.set(
      id,
      new ApiRequestError(429, { code: "rate_limited", message, details: { retryAfterMs: wait } }),
    );
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    const retryAt = 1_000 + DECK_AUTOSAVE_DEBOUNCE_MS + wait;
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    await clock.advance(RETRY_MS);
    expect(server.calls, "the fixed retry delay does not send before the stated wait").toHaveLength(1);
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    server.state.refusals.delete(id);
    await clock.advance(wait - RETRY_MS);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R192 a rate limit with no stated wait is tried again after the retry delay", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    server.state.refusals.set(id, new ApiRequestError(429, { code: "rate_limited", message: "Slow down." }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "error", message: "Slow down." });

    server.state.refusals.delete(id);
    await clock.advance(RETRY_MS);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R192 a 429 refusal of another code keeps the fixed retry delay", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    server.state.refusals.set(
      id,
      new ApiRequestError(429, { code: "too_many_requests", message: "Slow down.", details: { retryAfterMs: RETRY_MS * 4 } }),
    );
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(store.getSnapshot().status).toEqual({ state: "error", message: "Slow down." });

    server.state.refusals.delete(id);
    await clock.advance(RETRY_MS);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R192 a stated wait shorter than the retry delay waits the retry delay", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    server.state.refusals.set(
      id,
      new ApiRequestError(429, { code: "rate_limited", message: "Slow down.", details: { retryAfterMs: 1_000 } }),
    );
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    const retryAt = 1_000 + DECK_AUTOSAVE_DEBOUNCE_MS + RETRY_MS;
    expect(store.getSnapshot().status).toEqual({ state: "error", message: "Slow down.", retryAt });

    await clock.advance(1_000);
    expect(server.calls, "a short wait does not send early").toHaveLength(1);

    server.state.refusals.delete(id);
    await clock.advance(RETRY_MS - 1_000);
    expect(server.decks.has(id)).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R192 other transient failures keep the fixed retry even when they name a wait", async () => {
    for (const refusal of [
      new ApiRequestError(503, { code: "unavailable", message: "The server is waking up.", details: { retryAfterMs: RETRY_MS * 4 } }),
      new ApiRequestError(401, { code: "unauthorized", message: "Renewing the session.", details: { retryAfterMs: RETRY_MS * 4 } }),
    ]) {
      const server = fakeServer();
      const clock = manualClock();
      const store = open({ api: server.api, clock });
      const id = store.createDeck({ name: "Aggro" }) ?? "";
      server.state.refusals.set(id, refusal);
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
      expect(store.getSnapshot().status).toEqual({ state: "error", message: refusal.message });

      server.state.refusals.delete(id);
      await clock.advance(RETRY_MS);
      expect(server.decks.has(id)).toBe(true);
      expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
    }
  });

  it("R192 an edit during the wait rides the scheduled retry", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const wait = RETRY_MS * 4;
    const message = "Slow down.";
    server.state.refusals.set(
      id,
      new ApiRequestError(429, { code: "rate_limited", message, details: { retryAfterMs: wait } }),
    );
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    const retryAt = 1_000 + DECK_AUTOSAVE_DEBOUNCE_MS + wait;
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    store.updateDeck(id, { name: "Aggro 2" });
    store.updateDeck(id, { name: "Aggro 3" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "edits during the wait ride the armed retry instead of firing a refused pass").toHaveLength(1);
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    server.state.refusals.delete(id);
    await clock.advance(wait - DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "the wait fires one pass carrying every edit made meanwhile").toHaveLength(2);
    expect(server.decks.get(id)?.name).toBe("Aggro 3");
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R192 an edit made while its pass is in flight does not fire mid-wait", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const wait = RETRY_MS * 4;
    const message = "Slow down.";
    server.state.refusals.set(
      id,
      new ApiRequestError(429, { code: "rate_limited", message, details: { retryAfterMs: wait } }),
    );
    const release = server.holdRequests();
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "the pass starts held").toHaveLength(1);

    store.updateDeck(id, { name: "Aggro 2" });
    release();
    await settle({ macrotasks: 5, ticks: 0, act: false });
    const retryAt = 1_000 + DECK_AUTOSAVE_DEBOUNCE_MS + wait;
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "the in-flight edit's debounce was dropped when the retry armed").toHaveLength(1);
    expect(store.getSnapshot().status).toEqual({ state: "error", message, retryAt });

    server.state.refusals.delete(id);
    await clock.advance(wait - DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "the wait fires one pass carrying the in-flight edit").toHaveLength(2);
    expect(server.decks.get(id)?.name).toBe("Aggro 2");
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });

  it("R7732000 an edit during an offline wait rides the armed retry", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    server.state.offline = true;
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls).toHaveLength(1);
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_MESSAGE });

    store.updateDeck(id, { name: "Aggro 2" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "edits during an offline wait ride the armed retry instead of firing at once").toHaveLength(1);
    expect(store.getSnapshot().status).toEqual({ state: "offline", message: OFFLINE_MESSAGE });

    server.state.offline = false;
    await clock.advance(RETRY_MS - DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls, "the retry fires one pass carrying the edit").toHaveLength(2);
    expect(server.decks.get(id)?.name).toBe("Aggro 2");
    expect(store.getSnapshot().status).toEqual({ state: "saved", message: null });
  });
});

describe("one request a pass (R3212001)", () => {
  function seeded(decks: SavedDeck[], trios: SavedTrio[] = [], limits?: Partial<DecksResponse["limits"]>) {
    const server = fakeServer({ decks: limits?.decks ?? MAX_SAVED_DECKS, trios: limits?.trios ?? MAX_SAVED_TRIOS });
    for (const deck of decks) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    for (const trio of trios) server.trios.set(trio.id, { name: trio.name, deckIds: trio.deckIds });
    const clock = manualClock();
    const initial = response(decks, trios);
    const store = open({ api: server.api, clock, server: { ...initial, limits: { ...initial.limits, ...limits } } });
    return { server, clock, store };
  }

  it("R3212001 one pass sends every dirty deck, trio and deletion in one request, in the server's order", async () => {
    const { server, clock, store } = seeded(
      [savedDeck("d1", "Aggro", [], 1), savedDeck("d2", "Control", [], 2)],
      [savedTrio("t1", "Ladder", ["d1", "d2", null], 3), savedTrio("t2", "Casual", [null, null, null], 4)],
    );
    store.updateDeck("d2", { name: "Control 2" });
    const fresh = store.createDeck({ name: "Fresh" }) ?? "";
    const trio = store.createTrio({ name: "New", deckIds: [fresh, null, null] }) ?? "";
    store.deleteTrio("t2");
    // Empties t1's slot, so t1 is saved too.
    store.deleteDeck("d1");
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.batches).toHaveLength(1);
    const [batch] = server.batches;
    expect(batch?.decks.map((deck) => deck.id)).toEqual(["d2", fresh]);
    expect(batch?.trios.map((entry) => entry.id)).toEqual(["t1", trio]);
    expect(batch?.deletedTrios).toEqual(["t2"]);
    expect(batch?.deletedDecks).toEqual(["d1"]);
    expect(batch?.decks[0]).toEqual({ id: "d2", name: "Control 2", cards: [], catalogVersion: CATALOG_VERSION, portrait: null });
    expect(server.calls.map((call) => `${call.op} ${call.id}`), "the server's order: decks, trios, then the deletions").toEqual([
      "putDeck d2",
      `putDeck ${fresh}`,
      "putTrio t1",
      `putTrio ${trio}`,
      "deleteTrio t2",
      "deleteDeck d1",
    ]);
    expect(server.trios.get(trio)?.deckIds, "a trio naming a deck of its own request lands").toEqual([fresh, null, null]);
    expect(server.decks.has("d1")).toBe(false);
    expect(store.getSnapshot().unsynced.size).toBe(0);
    expect(store.getSnapshot().status.state).toBe("saved");
  });

  it("R3212001 a refused item is marked in the server's words and the rest of its request are saved", async () => {
    const { server, clock, store } = seeded([savedDeck("d1", "Aggro", [], 1)], [savedTrio("t1", "Ladder", [null, null, null], 2)]);
    const refused = store.createDeck({ name: "Over the cap" }) ?? "";
    const kept = store.createDeck({ name: "Fits" }) ?? "";
    const trio = store.createTrio({ name: "New", deckIds: [kept, null, null] }) ?? "";
    store.deleteTrio("t1");
    store.deleteDeck("d1");
    const message = "You already have 10 decks. Delete one first.";
    server.state.refusals.set(refused, new ApiRequestError(409, { code: "conflict", message, details: { limit: MAX_SAVED_DECKS } }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(server.batches).toHaveLength(1);
    const snapshot = store.getSnapshot();
    expect(snapshot.refused.get(refused)).toBe(message);
    expect([...snapshot.unsynced]).toEqual([refused]);
    expect(snapshot.status).toEqual({ state: "error", message });
    expect(server.decks.has(kept)).toBe(true);
    expect(server.trios.get(trio)?.deckIds).toEqual([kept, null, null]);
    expect(server.trios.has("t1")).toBe(false);
    expect(server.decks.has("d1")).toBe(false);
    expect(snapshot.decks.map((deck) => deck.id)).toEqual([refused, kept]);

    await clock.advance(RETRY_MS * 2);
    expect(server.batches, "a refused body is not sent again unchanged").toHaveLength(1);
  });

  it("R3212001 more than DECK_SYNC_ITEMS_MAX items go in requests of at most that many", async () => {
    const { server, clock, store } = seeded([], [], { decks: DECK_SYNC_ITEMS_MAX + 2 });
    const ids = Array.from({ length: DECK_SYNC_ITEMS_MAX + 2 }, (_unused, at) => store.createDeck({ name: `Deck ${String(at)}` }) ?? "");
    const trio = store.createTrio({ name: "Last", deckIds: [ids.at(-1) ?? null, null, null] }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    const sizes = server.batches.map((batch) => batch.decks.length + batch.trios.length + batch.deletedTrios.length + batch.deletedDecks.length);
    expect(sizes).toEqual([DECK_SYNC_ITEMS_MAX, 3]);
    expect(server.batches[0]?.trios, "the decks go first").toEqual([]);
    expect(server.batches[1]?.decks.map((deck) => deck.id)).toEqual(ids.slice(DECK_SYNC_ITEMS_MAX));
    expect(server.batches[1]?.trios.map((entry) => entry.id)).toEqual([trio]);
    expect(server.decks.size).toBe(DECK_SYNC_ITEMS_MAX + 2);
    expect(server.trios.has(trio)).toBe(true);
    expect(store.getSnapshot().unsynced.size).toBe(0);
    expect(store.getSnapshot().status.state).toBe("saved");
  });
});

describe("a deletion at the limit goes before what takes its place (R9415000)", () => {
  /** The account as the server holds it, `deckCount` decks (d1…) and `trioCount` trios (t1…), and a store over it. */
  function holding(deckCount: number, trioCount: number, storage: StorageLike = memoryStorage()) {
    const server = fakeServer();
    const decks = Array.from({ length: deckCount }, (_unused, at) => savedDeck(`d${String(at + 1)}`, `Deck ${String(at + 1)}`, [], at + 1));
    const trios = Array.from({ length: trioCount }, (_unused, at) =>
      savedTrio(`t${String(at + 1)}`, `Trio ${String(at + 1)}`, [null, null, null], 100 + at),
    );
    for (const deck of decks) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    for (const trio of trios) server.trios.set(trio.id, { name: trio.name, deckIds: trio.deckIds });
    const clock = manualClock();
    const store = open({ api: server.api, clock, storage, server: response(decks, trios) });
    return { server, clock, store };
  }

  type Server = ReturnType<typeof fakeServer>;
  type Sent = { decks: string[]; trios: string[]; deletedTrios: string[]; deletedDecks: string[] };

  /** Each request's ids, by list. */
  const requests = (server: Server): Sent[] =>
    server.batches.map((batch) => ({
      decks: batch.decks.map((deck) => deck.id),
      trios: batch.trios.map((trio) => trio.id),
      deletedTrios: [...batch.deletedTrios],
      deletedDecks: [...batch.deletedDecks],
    }));
  const request = (part: Partial<Sent>): Sent => ({ decks: [], trios: [], deletedTrios: [], deletedDecks: [], ...part });

  /** Decks at their limit of 10 and trios at theirs of 5, each case's one kind of item. */
  const KINDS = [
    {
      noun: "deck",
      limit: MAX_SAVED_DECKS,
      doomed: "d1",
      other: "d2",
      open: (count: number, storage?: StorageLike) => holding(count, 0, storage),
      make: (store: DeckStore) => store.createDeck({ name: "Fresh" }) ?? "",
      rename: (store: DeckStore, id: string, name: string) => store.updateDeck(id, { name }),
      remove: (store: DeckStore, id: string) => store.deleteDeck(id),
      kept: (server: Server): ReadonlyMap<string, { name: string }> => server.decks,
      saves: (ids: string[]) => request({ decks: ids }),
      deletion: (id: string) => request({ deletedDecks: [id] }),
      both: (ids: string[], id: string) => request({ decks: ids, deletedDecks: [id] }),
      mirrored: (item: Record<string, unknown>, deleted: string) => ({
        decks: [{ item: { ...item, cards: [], portrait: null }, dirty: true }],
        trios: [],
        deletedDecks: [deleted],
        deletedTrios: [],
      }),
    },
    {
      noun: "trio",
      limit: MAX_SAVED_TRIOS,
      doomed: "t1",
      other: "t2",
      open: (count: number, storage?: StorageLike) => holding(0, count, storage),
      make: (store: DeckStore) => store.createTrio({ name: "Fresh" }) ?? "",
      rename: (store: DeckStore, id: string, name: string) => store.updateTrio(id, { name }),
      remove: (store: DeckStore, id: string) => store.deleteTrio(id),
      kept: (server: Server): ReadonlyMap<string, { name: string }> => server.trios,
      saves: (ids: string[]) => request({ trios: ids }),
      deletion: (id: string) => request({ deletedTrios: [id] }),
      both: (ids: string[], id: string) => request({ trios: ids, deletedTrios: [id] }),
      mirrored: (item: Record<string, unknown>, deleted: string) => ({
        decks: [],
        trios: [{ item: { ...item, deckIds: [null, null, null] }, dirty: true }],
        deletedDecks: [],
        deletedTrios: [deleted],
      }),
    },
  ];

  function expectAllSaved(store: DeckStore): void {
    const snapshot = store.getSnapshot();
    expect([...snapshot.refused]).toEqual([]);
    expect([...snapshot.unsynced]).toEqual([]);
    expect(snapshot.status).toEqual({ state: "saved", message: null });
  }

  it("R9415000 a deck or trio made offline after a deletion at the limit follows the deletion once back online", async () => {
    for (const kind of KINDS) {
      const { server, clock, store } = kind.open(kind.limit);
      server.state.offline = true;
      // As the workshop's New button does (R2119000): the held deletion goes at once, then the item is made.
      kind.remove(store, kind.doomed);
      await store.flush();
      const made = kind.make(store);
      expect(store.getSnapshot().status.state).toBe("offline");

      server.state.offline = false;
      await clock.advance(RETRY_MS);

      expect(requests(server), kind.noun).toEqual([kind.deletion(kind.doomed), kind.deletion(kind.doomed), kind.saves([made])]);
      expect(kind.kept(server).size).toBe(kind.limit);
      expect(kind.kept(server).has(made)).toBe(true);
      expect(kind.kept(server).has(kind.doomed)).toBe(false);
      expectAllSaved(store);
    }
  });

  it("R9415000 the same holds while another save is in flight", async () => {
    for (const kind of KINDS) {
      const { server, clock, store } = kind.open(kind.limit);
      const release = server.holdRequests();
      kind.rename(store, kind.other, "Renamed");
      void store.flush();
      kind.remove(store, kind.doomed);
      const flushed = store.flush();
      const made = kind.make(store);
      release();
      await flushed;
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

      expect(requests(server), kind.noun).toEqual([kind.saves([kind.other]), kind.deletion(kind.doomed), kind.saves([made])]);
      expect(kind.kept(server).size).toBe(kind.limit);
      expect(kind.kept(server).has(made)).toBe(true);
      expectAllSaved(store);
    }
  });

  it("R9415000 a new visit holds a mirror-only deck or trio behind the mirror's pending deletion", async () => {
    for (const kind of KINDS) {
      const made = mint();
      const storage = memoryStorage();
      const item = { id: made, name: "Fresh", createdAt: 1_000, updatedAt: 1_000 };
      storage.setItem(mirrorKey(PROFILE), JSON.stringify({ v: 1, ...kind.mirrored(item, kind.doomed) }));
      const { server, clock, store } = kind.open(kind.limit, storage);
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

      expect(requests(server), kind.noun).toEqual([kind.deletion(kind.doomed), kind.saves([made])]);
      expect(kind.kept(server).size).toBe(kind.limit);
      expect(kind.kept(server).has(made)).toBe(true);
      expectAllSaved(store);
    }
  });

  it("R9415000 an edit to a stored deck or trio goes with the deletion, only the new one waits", async () => {
    for (const kind of KINDS) {
      const { server, clock, store } = kind.open(kind.limit - 1);
      // The last free place: saved on this visit while it is edited, so it is stored and still unsaved.
      const release = server.holdRequests();
      const first = kind.make(store);
      const flushed = store.flush();
      kind.rename(store, first, "Edited in flight");
      release();
      await flushed;
      kind.rename(store, kind.other, "Renamed");
      kind.remove(store, kind.doomed);
      const made = kind.make(store);
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

      expect(requests(server), kind.noun).toEqual([
        kind.saves([first]),
        kind.both([kind.other, first], kind.doomed),
        kind.saves([made]),
      ]);
      expect(kind.kept(server).get(first)?.name).toBe("Edited in flight");
      expect(kind.kept(server).size).toBe(kind.limit);
      expectAllSaved(store);
    }
  });

  it("R9415000 a trio naming a held deck lands after it", async () => {
    const { server, clock, store } = holding(MAX_SAVED_DECKS, 0);
    store.deleteDeck("d1");
    const deck = store.createDeck({ name: "Fresh" }) ?? "";
    const trio = store.createTrio({ name: "Ladder", deckIds: [deck, null, null] }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(requests(server)).toEqual([
      request({ trios: [trio], deletedDecks: ["d1"] }),
      request({ decks: [deck] }),
      request({ trios: [trio] }),
    ]);
    expect(server.trios.get(trio)?.deckIds).toEqual([deck, null, null]);
    expectAllSaved(store);
  });

  it("R9415000 a refused deletion comes back and the new deck or trio is refused once", async () => {
    for (const kind of KINDS) {
      const { server, clock, store } = kind.open(kind.limit);
      const message = "This account can't change its decks.";
      server.state.refusals.set(kind.doomed, new ApiRequestError(403, { code: "forbidden", message }));
      kind.remove(store, kind.doomed);
      const made = kind.make(store);
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

      const atLimit = atCap(kind.noun === "deck" ? "decks" : "trios", kind.limit).message;
      expect(requests(server), kind.noun).toEqual([kind.deletion(kind.doomed), kind.saves([made])]);
      expect(store.getSnapshot().refused).toEqual(
        new Map([
          [kind.doomed, message],
          [made, atLimit],
        ]),
      );
      await clock.advance(RETRY_MS * 3);
      expect(server.batches, "neither is sent again").toHaveLength(2);
    }
  });

  it("R9415000 below the limit a new deck or trio and a deletion share one request", async () => {
    for (const kind of KINDS) {
      const { server, clock, store } = kind.open(kind.limit - 1);
      kind.remove(store, kind.doomed);
      const made = kind.make(store);
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

      expect(requests(server), kind.noun).toEqual([kind.both([made], kind.doomed)]);
      expectAllSaved(store);
    }
  });
});

// Names

describe("the name a save sends", () => {
  it("R256 an empty or blank name saves as the fallback", () => {
    expect(deckNameForSave("", DECK_NAME_MAX_LENGTH)).toBe(UNTITLED_DECK);
    expect(deckNameForSave("   ", DECK_NAME_MAX_LENGTH)).toBe(UNTITLED_DECK);
    expect(trioNameForSave("", DECK_NAME_MAX_LENGTH)).toBe(UNTITLED_TRIO);
  });

  it("R256 whitespace is collapsed and trimmed", () => {
    expect(deckNameForSave("  Big \n  Tempo ", DECK_NAME_MAX_LENGTH)).toBe("Big Tempo");
  });

  it("R256 a long name is cut to the limit in characters, an emoji counting as one", () => {
    const long = "🂡".repeat(DECK_NAME_MAX_LENGTH + 5);
    const saved = deckNameForSave(long, DECK_NAME_MAX_LENGTH);
    expect([...saved]).toHaveLength(DECK_NAME_MAX_LENGTH);
    expect(deckNameForSave("x".repeat(DECK_NAME_MAX_LENGTH), DECK_NAME_MAX_LENGTH)).toHaveLength(DECK_NAME_MAX_LENGTH);
  });

  it("R256 a name with a control character saves as the fallback", () => {
    expect(deckNameForSave("Aggro\u0007", DECK_NAME_MAX_LENGTH)).toBe(UNTITLED_DECK);
    expect(trioNameForSave("Ladder\u0000", DECK_NAME_MAX_LENGTH)).toBe(UNTITLED_TRIO);
  });
});

describe("a trio import", () => {
  const code = {
    name: "Shared trio",
    slots: [
      { name: "One", cards: [fixtureCardId(1), fixtureCardId(2)] },
      null,
      { name: "Three", cards: [fixtureCardId(3)] },
    ],
  } as const;

  it("R341 makes the decks and the trio in one request, and lists them as saved", async () => {
    const server = fakeServer();
    const store = open({ api: server.api });
    const result = await store.importTrio(code);
    expect(result.ok).toBe(true);
    expect(server.calls.map((call) => call.op)).toEqual(["importTrio"]);
    const snapshot = store.getSnapshot();
    expect(snapshot.decks.map((deck) => deck.name)).toEqual(["One", "Three"]);
    expect(snapshot.unsynced.size).toBe(0);
    const trio = snapshot.trios[0];
    expect(result.ok ? result.trioId : "").toBe(trio?.id);
    expect(trio?.deckIds).toEqual([snapshot.decks[0]?.id, null, snapshot.decks[1]?.id]);
    expect(trio?.name).toBe("Shared trio");
    await settle({ macrotasks: 5, ticks: 0, act: false });
    expect(server.calls).toHaveLength(1);
  });

  it("R340 refuses at the caps before sending anything, with exactly the slots it needs", async () => {
    const server = fakeServer();
    const full = Array.from({ length: MAX_SAVED_DECKS - 1 }, (_unused, at) => savedDeck(mint(), `D${String(at)}`, [], at));
    for (const deck of full) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    const store = open({ api: server.api, server: response(full) });
    const result = await store.importTrio(code);
    // R340: use the shared validator's message, never a client copy.
    const room = checkImportRoom({
      saved: { decks: MAX_SAVED_DECKS - 1, trios: 0 },
      limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS },
      adding: { decks: 2, trios: 1 },
    });
    expect(room).toMatchObject({ ok: false, decksShort: 1, triosShort: 0 });
    expect(result).toEqual({ ok: false, message: room.ok ? "" : room.message });
    expect(server.calls).toEqual([]);
    expect(store.getSnapshot().decks).toHaveLength(MAX_SAVED_DECKS - 1);
    expect(store.getSnapshot().trios).toEqual([]);
  });

  it("R341 sends what is unsaved first, so a deck deleted to make room is gone at the server too", async () => {
    const server = fakeServer();
    const full = Array.from({ length: MAX_SAVED_DECKS }, (_unused, at) => savedDeck(mint(), `D${String(at)}`, [], at));
    for (const deck of full) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    const store = open({ api: server.api, server: response(full) });
    store.deleteDeck(full[0]?.id ?? "");
    store.deleteDeck(full[1]?.id ?? "");
    const result = await store.importTrio(code);
    expect(result.ok).toBe(true);
    expect(server.calls.map((call) => call.op)).toEqual(["deleteDeck", "deleteDeck", "importTrio"]);
    expect(store.getSnapshot().decks).toHaveLength(MAX_SAVED_DECKS);
  });

  it("R341 refuses while a deletion made to make room has not reached the server, and sends nothing", async () => {
    const server = fakeServer();
    const full = Array.from({ length: MAX_SAVED_DECKS }, (_unused, at) => savedDeck(mint(), `D${String(at)}`, [], at));
    for (const deck of full) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    const store = open({ api: server.api, server: response(full) });
    server.state.refusals.set(
      full[0]?.id ?? "",
      new ApiRequestError(503, { code: "unavailable", message: "The server is waking up." }),
    );
    store.deleteDeck(full[0]?.id ?? "");
    store.deleteDeck(full[1]?.id ?? "");
    expect(await store.importTrio(code)).toEqual({ ok: false, message: IMPORT_UNSAVED_MESSAGE });
    expect(server.calls.some((call) => call.op === "importTrio")).toBe(false);
  });

  it("R341 lists the imported decks in their slots' order, whatever their ids", async () => {
    const server = fakeServer();
    const descending = ["00000000-0000-4000-8000-00000000fff9", "00000000-0000-4000-8000-00000000fff8", "00000000-0000-4000-8000-00000000fff7", "00000000-0000-4000-8000-00000000fff6"];
    const store = open({ api: { ...server.api, importTrio: async () => ({}) }, newId: () => descending.shift() ?? mint() });
    expect((await store.importTrio(code)).ok).toBe(true);
    expect(store.getSnapshot().decks.map((deck) => deck.name)).toEqual(["One", "Three"]);
  });

  it("R341 offline makes nothing, and a retry of the same import reuses its ids", async () => {
    const server = fakeServer();
    const store = open({ api: server.api });
    server.state.offline = true;
    expect(await store.importTrio(code)).toEqual({ ok: false, message: IMPORT_OFFLINE_MESSAGE });
    expect(store.getSnapshot().decks).toEqual([]);
    expect(store.getSnapshot().trios).toEqual([]);
    const first = server.calls.find((call) => call.op === "importTrio")?.body as TrioImportInput | undefined;

    server.state.offline = false;
    expect((await store.importTrio(code)).ok).toBe(true);
    const second = server.calls.filter((call) => call.op === "importTrio").at(-1)?.body as TrioImportInput | undefined;
    expect(second?.trio.id).toBe(first?.trio.id);
    expect(second?.slots.map((deck) => deck?.id ?? null)).toEqual(first?.slots.map((deck) => deck?.id ?? null));
  });

  it("R341 shows a refusal in the server's words and makes nothing", async () => {
    const server = fakeServer();
    const failing = {
      ...server.api,
      importTrio: async () => {
        throw new ApiRequestError(400, { code: "bad_request", message: "The server refused deck 1." });
      },
    };
    const refusing = open({ api: failing });
    expect(await refusing.importTrio(code)).toEqual({ ok: false, message: "The server refused deck 1." });
    expect(refusing.getSnapshot().decks).toEqual([]);
    expect(refusing.getSnapshot().trios).toEqual([]);
  });
});

// The deck's playmat, backdrop and card back (R1297000)
describe("the deck's playmat, backdrop and card back (R1297000)", () => {
  it("R1297000 a deck's picks ride the snapshot, the mirror and the PUT, and null clears one", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const store = open({ api: server.api, clock, storage });

    const id = store.createDeck({ name: "Aggro", tableCosmetic: "table-felt", cardBackCosmetic: "card-back-blueprint" }) ?? "";
    expect(store.getSnapshot().decks[0]).toMatchObject({ tableCosmetic: "table-felt", cardBackCosmetic: "card-back-blueprint" });
    expect(store.getSnapshot().decks[0]?.fieldCosmetic).toBeUndefined();
    const mirrored = parseMirror(storage.data.get(mirrorKey(PROFILE)) ?? null);
    expect(mirrored?.decks[0]?.item).toMatchObject({ tableCosmetic: "table-felt", cardBackCosmetic: "card-back-blueprint" });

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)).toEqual({
      name: "Aggro",
      cards: [],
      catalogVersion: CATALOG_VERSION,
      portrait: null,
      tableCosmetic: "table-felt",
      cardBackCosmetic: "card-back-blueprint",
    });

    store.updateDeck(id, { fieldCosmetic: "field-rain" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    store.updateDeck(id, { name: "Aggro v2" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)).toMatchObject({
      name: "Aggro v2",
      tableCosmetic: "table-felt",
      fieldCosmetic: "field-rain",
      cardBackCosmetic: "card-back-blueprint",
    });

    // null clears one: the PUT leaves it out, which the server stores as none.
    store.updateDeck(id, { tableCosmetic: null });
    expect(store.getSnapshot().unsynced.has(id)).toBe(true);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get(id)?.tableCosmetic).toBeUndefined();
    expect(server.decks.get(id)).toMatchObject({ fieldCosmetic: "field-rain", cardBackCosmetic: "card-back-blueprint" });
    expect(store.getSnapshot().decks[0]?.tableCosmetic ?? null).toBeNull();
  });

  it("R1297000 the server's picks come in, the same pick again is a no-op, and a mirror without them reads as none", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      server: response([{ ...savedDeck("d1", "Aggro", [], 1), fieldCosmetic: "field-embers" }]),
    });
    expect(store.getSnapshot().decks[0]?.fieldCosmetic).toBe("field-embers");

    store.updateDeck("d1", { fieldCosmetic: "field-embers", tableCosmetic: null });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls).toEqual([]);

    store.updateDeck("d1", { cardBackCosmetic: "card-back-lacquer" });
    expect(store.getSnapshot().unsynced.has("d1")).toBe(true);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")).toMatchObject({ fieldCosmetic: "field-embers", cardBackCosmetic: "card-back-lacquer" });

    // A mirror row written before the columns, and one holding a pick no text can be, keep none.
    const storage = memoryStorage();
    storage.setItem(
      mirrorKey(PROFILE),
      JSON.stringify({
        v: 1,
        decks: [
          { item: { id: "d2", name: "Old deck", cards: [], createdAt: 1, updatedAt: 1 }, dirty: true },
          { item: { id: "d3", name: "Odd deck", cards: [], tableCosmetic: 7, fieldCosmetic: "", createdAt: 2, updatedAt: 2 }, dirty: true },
        ],
        trios: [],
        deletedDecks: [],
        deletedTrios: [],
      }),
    );
    const mirrored = parseMirror(storage.getItem(mirrorKey(PROFILE)));
    for (const entry of mirrored?.decks ?? []) {
      expect(entry.item.tableCosmetic).toBeUndefined();
      expect(entry.item.fieldCosmetic).toBeUndefined();
      expect(entry.item.cardBackCosmetic).toBeUndefined();
    }
  });
});

// The deck's portrait (R641)
describe("the deck's portrait (R641)", () => {
  it("R641 a created deck's portrait rides the snapshot, the mirror and the PUT", async () => {
    const server = fakeServer();
    const storage = memoryStorage();
    const clock = manualClock();
    const store = open({ api: server.api, clock, storage });

    const id = store.createDeck({ name: "Aggro", portrait: "gary" }) ?? "";
    expect(store.getSnapshot().decks[0]?.portrait).toBe("gary");
    // Mirror before waiting — never lose work.
    const mirrored = parseMirror(storage.data.get(mirrorKey(PROFILE)) ?? null);
    expect(mirrored?.decks[0]?.item.portrait).toBe("gary");

    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    const put = server.calls.find((call) => call.op === "putDeck")?.body as DeckInput | undefined;
    expect(put?.portrait).toBe("gary");
    expect(server.decks.get(id)?.portrait).toBe("gary");
    expect(store.getSnapshot().unsynced.has(id)).toBe(false);
  });

  it("R641 updateDeck carries a new portrait, keeps it over an unrelated edit, and clears on null", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      server: response([savedDeck("d1", "Aggro", [], 1)]),
    });

    store.updateDeck("d1", { portrait: "timmy" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")?.portrait).toBe("timmy");

    store.updateDeck("d1", { name: "Aggro v2" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")).toMatchObject({ name: "Aggro v2", portrait: "timmy" });

    store.updateDeck("d1", { portrait: null });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")?.portrait).toBeNull();
    expect(store.getSnapshot().decks[0]?.portrait).toBeNull();
  });

  it("R641 a portrait-only edit still saves; the same portrait again is a no-op", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({
      api: server.api,
      clock,
      server: response([{ ...savedDeck("d1", "Aggro", [], 1), portrait: "gary" }]),
    });

    store.updateDeck("d1", { portrait: "gary" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.calls).toEqual([]);

    store.updateDeck("d1", { portrait: "shredder" });
    expect(store.getSnapshot().unsynced.has("d1")).toBe(true);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")?.portrait).toBe("shredder");
  });

  it("R641 a mirror row written before the portrait column reads back `null`", () => {
    const storage = memoryStorage();
    storage.setItem(
      mirrorKey(PROFILE),
      JSON.stringify({
        v: 1,
        decks: [
          {
            item: { id: "d1", name: "Old deck", cards: [fixtureCardId(1)], createdAt: 1, updatedAt: 1 },
            dirty: true,
          },
        ],
        trios: [],
        deletedDecks: [],
        deletedTrios: [],
      }),
    );
    const mirrored = parseMirror(storage.getItem(mirrorKey(PROFILE)));
    expect(mirrored?.decks[0]?.item.portrait).toBeNull();

    const store = open({ api: fakeServer().api, storage, server: response([]) });
    const item = store.getSnapshot().decks[0];
    expect(item?.portrait).toBeNull();
    expect(portraitOrDefault(item?.portrait)).toBe("vanilla");
    expect(portraitOrDefault("not-a-portrait")).toBe("vanilla");
    expect(portraitOrDefault("gary")).toBe("gary");
  });

  it("R641 a server row's `null` portrait reads vanilla through portraitOrDefault", () => {
    const store = open({
      api: fakeServer().api,
      server: response([savedDeck("d1", "Aggro", [fixtureCardId(1)], 1)]),
    });
    const item = store.getSnapshot().decks[0];
    expect(item?.portrait).toBeNull();
    expect(portraitOrDefault(item?.portrait ?? null)).toBe("vanilla");
  });

  it("R641 an imported trio's decks arrive portrait: null — the codes carry none", async () => {
    const server = fakeServer();
    const store = open({ api: server.api });
    const result = await store.importTrio({
      name: "Shared trio",
      slots: [{ name: "One", cards: [fixtureCardId(1)] }, null, null],
    });
    expect(result.ok).toBe(true);
    expect(store.getSnapshot().decks[0]?.portrait).toBeNull();
  });
});

describe("a deck's kept versions (R2100000)", () => {
  const AGGRO = [fixtureCardId(1), fixtureCardId(2)];

  function kept(): DeckVersion[] {
    return [
      { id: "v2", name: "Aggro", cards: [...AGGRO], savedAt: 2_000 },
      { id: "v1", name: "First", cards: [fixtureCardId(3)], savedAt: 1_000 },
    ];
  }

  function seeded(server: ReturnType<typeof fakeServer>, clock = manualClock()): DeckStore {
    server.decks.set("d1", { name: "Aggro", cards: [...AGGRO], catalogVersion: CATALOG_VERSION, portrait: "gary" });
    server.versions.set("d1", kept());
    return open({ api: server.api, clock, server: response([{ ...savedDeck("d1", "Aggro", [...AGGRO], 1), portrait: "gary" }]) });
  }

  it("R2100000 a restore sends the deck's unsaved edit first, then takes the server's deck as saved", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = seeded(server, clock);
    store.updateDeck("d1", { cards: [...AGGRO, fixtureCardId(4)] });

    const result = await store.restoreDeckVersion("d1", "v1");
    expect(server.calls.map((call) => `${call.op} ${call.versionId ?? call.id}`)).toEqual(["putDeck d1", "restoreDeckVersion v1"]);
    expect(server.decks.get("d1")).toMatchObject({ name: "First", cards: [fixtureCardId(3)], catalogVersion: CATALOG_VERSION });
    expect(result).toEqual({ ok: true, versions: [{ ...kept()[1], id: "v1-restored", savedAt: RESTORED_AT }, ...kept()] });
    expect(store.getSnapshot().decks[0]).toMatchObject({ id: "d1", name: "First", cards: [fixtureCardId(3)], portrait: "gary", updatedAt: RESTORED_AT });
    expect(store.getSnapshot().unsynced.has("d1")).toBe(false);
    expect(store.getSnapshot().status.state).toBe("saved");

    // The restore is no edit, so the autosave has nothing to send.
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS * 2);
    expect(server.calls).toHaveLength(2);
  });

  it("R2100000 an edit made while a restore is on its way stays, and saves over it", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = seeded(server, clock);
    const release = server.holdRequests();
    const restoring = store.restoreDeckVersion("d1", "v1");
    await settle();
    expect(server.calls.map((call) => call.op)).toEqual(["restoreDeckVersion"]);

    store.updateDeck("d1", { name: "Aggro, edited" });
    release();
    expect((await restoring).ok).toBe(true);
    expect(store.getSnapshot().decks[0]).toMatchObject({ name: "Aggro, edited", cards: AGGRO });
    expect(store.getSnapshot().unsynced.has("d1")).toBe(true);
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    expect(server.decks.get("d1")).toMatchObject({ name: "Aggro, edited", cards: AGGRO });
  });

  it("R2100000 offline, a restore restores nothing and says so", async () => {
    // An edit the server could not take stays unsaved, and the restore would save over it.
    const server = fakeServer();
    const store = seeded(server);
    server.state.offline = true;
    store.updateDeck("d1", { name: "Aggro, on the train" });
    expect(await store.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: RESTORE_OFFLINE_MESSAGE });
    expect(server.calls.map((call) => call.op)).toEqual(["putDeck"]);
    expect(store.getSnapshot().decks[0]?.name).toBe("Aggro, on the train");

    // With nothing unsaved, the restore itself cannot reach the server.
    const quiet = fakeServer();
    const clean = seeded(quiet);
    quiet.state.offline = true;
    expect(await clean.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: RESTORE_OFFLINE_MESSAGE });
    expect(quiet.calls.map((call) => call.op)).toEqual(["restoreDeckVersion"]);
    expect(clean.getSnapshot().decks[0]).toMatchObject({ name: "Aggro", cards: AGGRO });
    expect(quiet.decks.get("d1")).toMatchObject({ name: "Aggro", cards: AGGRO });
  });

  it("R2100000 a deck whose latest edit has not landed restores nothing, so the edit is never saved over", async () => {
    const server = fakeServer();
    const store = seeded(server);
    server.state.refusals.set("d1", new ApiRequestError(503, { code: "unavailable", message: "The server is waking up." }));
    store.updateDeck("d1", { name: "Aggro, edited" });
    expect(await store.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: RESTORE_UNSAVED_MESSAGE });
    expect(server.calls.map((call) => call.op)).toEqual(["putDeck"]);
    expect(store.getSnapshot().decks[0]?.name).toBe("Aggro, edited");
  });

  it("R2100000 a refused restore passes the server's sentence on", async () => {
    const server = fakeServer();
    const store = seeded(server);
    expect(await store.restoreDeckVersion("d1", "nope")).toEqual({ ok: false, message: "There is no such version." });
    const refusal = "The server refused this version.";
    server.state.refusals.set("d1", new ApiRequestError(400, { code: "bad_request", message: refusal }));
    expect(await store.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: refusal });
    const stale = "This page is out of date. Reload it to keep building.";
    server.state.refusals.set("d1", new ApiRequestError(409, { code: "update_required", message: stale }));
    expect(await store.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: stale });
    // #7340: the refused restore found the catalog moved, so the workshop is stale from here on.
    expect(store.getSnapshot().staleCatalog).toBe(true);
    expect(store.getSnapshot().status.state).toBe("stale");
    server.state.refusals.delete("d1");
    // A deck this device does not hold is never asked about.
    expect(await store.restoreDeckVersion("gone", "v1")).toEqual({ ok: false, message: "There is no such deck." });

    expect(server.calls.map((call) => call.op)).toEqual(["restoreDeckVersion", "restoreDeckVersion", "restoreDeckVersion"]);
    expect(store.getSnapshot().decks[0]).toMatchObject({ name: "Aggro", cards: AGGRO });
    expect(server.versions.get("d1")).toEqual(kept());
  });

  it("R2100000 the history is read from the server, and offline says so", async () => {
    const server = fakeServer();
    const store = seeded(server);
    expect(await store.deckVersions("d1")).toEqual({ ok: true, versions: kept() });

    // What is unsaved goes first, so the newest version is the deck the editor shows.
    store.updateDeck("d1", { name: "Aggro v2" });
    await store.deckVersions("d1");
    expect(server.calls.map((call) => call.op)).toEqual(["getDeckVersions", "putDeck", "getDeckVersions"]);

    // A deck the server does not hold for this account is its own 404, in its words.
    expect(await store.deckVersions("gone")).toMatchObject({ ok: false, failure: { reason: "server", status: 404, detail: "There is no such deck." } });
    server.state.offline = true;
    expect(await store.deckVersions("d1")).toMatchObject({ ok: false, failure: { reason: "offline" } });
  });
});

describe("the catalog a deck was last saved under (R2097000)", () => {
  it("R2097000 a server deck keeps the catalog version it was saved under", () => {
    const store = open({
      api: fakeServer().api,
      server: response([{ ...savedDeck("d1", "Aggro", [fixtureCardId(1)], 1), catalogVersion: "older" }]),
    });
    expect(store.getSnapshot().decks[0]?.catalogVersion).toBe("older");
  });

  it("R2097000 a deck made or edited here carries this build's catalog version", () => {
    const server = fakeServer();
    const store = open({
      api: server.api,
      server: response([{ ...savedDeck("d1", "Aggro", [fixtureCardId(1)], 1), catalogVersion: "older" }]),
    });
    const id = store.createDeck({ name: "Fresh" });
    expect(store.getSnapshot().decks.find((deck) => deck.id === id)?.catalogVersion).toBe(CATALOG_VERSION);
    store.updateDeck("d1", { name: "Aggro v2" });
    expect(store.getSnapshot().decks.find((deck) => deck.id === "d1")?.catalogVersion).toBe(CATALOG_VERSION);
  });

  it("R2097000 the mirror keeps an unsaved deck's catalog version", () => {
    const storage = memoryStorage();
    storage.setItem(
      mirrorKey(PROFILE),
      JSON.stringify({
        v: 1,
        decks: [
          {
            item: { id: "d1", name: "Old deck", cards: [fixtureCardId(1)], catalogVersion: "older", createdAt: 1, updatedAt: 1 },
            dirty: true,
          },
        ],
        trios: [],
        deletedDecks: [],
        deletedTrios: [],
      }),
    );
    const mirrored = parseMirror(storage.getItem(mirrorKey(PROFILE)));
    expect(mirrored?.decks[0]?.item.catalogVersion).toBe("older");

    storage.setItem(
      mirrorKey(PROFILE),
      JSON.stringify({
        v: 1,
        decks: [
          {
            item: { id: "d1", name: "Old deck", cards: [fixtureCardId(1)], createdAt: 1, updatedAt: 1 },
            dirty: true,
          },
        ],
        trios: [],
        deletedDecks: [],
        deletedTrios: [],
      }),
    );
    const bare = parseMirror(storage.getItem(mirrorKey(PROFILE)));
    expect(bare?.decks[0]?.item).toBeDefined();
    expect("catalogVersion" in (bare?.decks[0]?.item ?? {})).toBe(false);
  });
});

describe("R7340000 a stale catalog (#7340)", () => {
  const PATCH_VERSION = "patch-2-catalog";

  function staleServer(decks: SavedDeck[] = [], trios: SavedTrio[] = []): DecksResponse {
    return { ...response(decks, trios), catalogVersion: PATCH_VERSION };
  }

  it("R7340000 a server version newer than the client's marks the store stale before any save", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const storage = memoryStorage();
    const store = open({ api: server.api, clock, storage, server: staleServer() });

    expect(store.getSnapshot().staleCatalog).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "stale", message: STALE_CATALOG_MESSAGE });

    const id = store.createDeck({ name: "After the patch" }) ?? "";
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS + RETRY_MS);
    expect(server.batches, "a stale store sends nothing").toHaveLength(0);
    expect(clock.pending(), "a stale store schedules no retry").toBe(0);
    expect(store.getSnapshot().staleCatalog).toBe(true);
    expect(store.getSnapshot().unsynced.has(id)).toBe(true);
    expect(parseMirror(storage.getItem(mirrorKey(PROFILE)))?.decks.map((entry) => entry.item.id)).toContain(id);
  });

  it("R7340000 a stale store sends no import and no restore, with edits unsaved or none", async () => {
    const server = fakeServer();
    const deck = savedDeck("d1", "Aggro", [], 1);
    server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    const store = open({ api: server.api, server: staleServer([deck]) });
    const slots = [{ name: "One", cards: [fixtureCardId(1)] }, null, null] as const;
    expect(await store.restoreDeckVersion("d1", "v1")).toEqual({ ok: false, message: STALE_CATALOG_MESSAGE });
    expect(await store.importTrio({ name: "Clean", slots })).toEqual({ ok: false, message: STALE_CATALOG_MESSAGE });
    store.createDeck({ name: "After the patch" });
    expect(await store.importTrio({ name: "Unsaved", slots })).toEqual({ ok: false, message: STALE_CATALOG_MESSAGE });
    expect(server.calls.map((call) => call.op)).toEqual([]);
  });

  it("R7340000 a per-item 409 update_required marks the store stale and schedules no retry", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const initial = response([savedDeck("d1", "Aggro", [], 1)]);
    for (const deck of initial.decks) server.decks.set(deck.id, { name: deck.name, cards: deck.cards, catalogVersion: CATALOG_VERSION });
    const store = open({ api: server.api, clock, server: initial });
    const fresh = store.createDeck({ name: "Fresh" }) ?? "";
    const kept = store.createDeck({ name: "Fits" }) ?? "";
    const message = "Update required.";
    server.state.refusals.set(fresh, new ApiRequestError(409, { code: "update_required", message }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    const snapshot = store.getSnapshot();
    expect(snapshot.staleCatalog).toBe(true);
    expect(snapshot.status).toEqual({ state: "stale", message: STALE_CATALOG_MESSAGE });
    expect(snapshot.refused.has(fresh), "the raw server sentence is not kept").toBe(false);
    expect(server.decks.has(kept), "the rest of the request still lands").toBe(true);
    expect(server.batches).toHaveLength(1);
    await clock.advance(RETRY_MS * 2);
    expect(server.batches, "a stale store never retries").toHaveLength(1);
    expect(clock.pending(), "a stale store schedules no retry").toBe(0);
  });

  it("R7340000 a whole-request 409 update_required marks the store stale instead of transient", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const message = "Update required.";
    const refusing = {
      ...server.api,
      syncDecks: async (): Promise<never> => {
        throw new ApiRequestError(409, { code: "update_required", message });
      },
    };
    const store = open({ api: refusing, clock, server: response() });
    store.createDeck({ name: "Aggro" });
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    expect(store.getSnapshot().staleCatalog).toBe(true);
    expect(store.getSnapshot().status).toEqual({ state: "stale", message: STALE_CATALOG_MESSAGE });
    expect(clock.pending(), "no retry is scheduled").toBe(0);
    await clock.advance(RETRY_MS * 2);
    expect(store.getSnapshot().staleCatalog).toBe(true);
  });

  it("R7340000 other 409s still refuse without a reload prompt", async () => {
    const server = fakeServer();
    const clock = manualClock();
    const store = open({ api: server.api, clock });
    const id = store.createDeck({ name: "Aggro" }) ?? "";
    const message = "You already have 10 decks. Delete one first.";
    server.state.refusals.set(id, new ApiRequestError(409, { code: "conflict", message, details: { limit: MAX_SAVED_DECKS } }));
    await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);

    const snapshot = store.getSnapshot();
    expect(snapshot.staleCatalog).toBe(false);
    expect(snapshot.status).toEqual({ state: "error", message });
    expect(snapshot.refused.get(id)).toBe(message);
  });
});

describe("#4015 prototype pollution", () => {
  it("mirror with proto ids restores nothing polluted", () => {
    const storage = memoryStorage();
    storage.setItem(
      mirrorKey(PROFILE),
      `{"v":1,"decks":[` +
        `{"item":{"id":"__proto__","name":"Hostile","cards":[],"portrait":null,"createdAt":2,"updatedAt":2},"dirty":true},` +
        `{"item":{"id":"constructor","name":"Hostile","cards":[],"portrait":null,"createdAt":3,"updatedAt":3},"dirty":true},` +
        `{"item":{"id":"d1","name":"Real","cards":[],"portrait":null,"createdAt":1,"updatedAt":1},"dirty":true}],` +
        `"trios":[{"item":{"id":"__proto__","name":"Hostile","deckIds":[null,null,null],"createdAt":4,"updatedAt":4},"dirty":true}],` +
        `"deletedDecks":[],"deletedTrios":[]}`,
    );
    const mirrored = parseMirror(storage.getItem(mirrorKey(PROFILE)));
    expect(mirrored?.decks.map((entry) => entry.item.id)).toEqual(["d1"]);
    expect(mirrored?.trios).toEqual([]);
    const server = fakeServer();
    const store = open({ api: server.api, storage, server: response() });
    expect(store.getSnapshot().decks.map((deck) => deck.id)).toEqual(["d1"]);
    expect(store.getSnapshot().trios).toEqual([]);
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });
});
