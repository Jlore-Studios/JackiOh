// R633, R634: game settings kept on the account as well as the device, against the real stores
// (`groups.ts`) and a fake API that merges as the server does: only a strictly later group replaces.

import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AUDIO_SETTINGS_KEY } from "../audio/constants.ts";
import {
  DEFAULT_AUDIO_SETTINGS,
  isAudioSettingsUnsaved,
  readAudioSettings,
  resetAudioSettingsForTests,
  retryAudioSettingsPersist,
  writeAudioSettings,
} from "../audio/settings.ts";
import {
  COSMETICS_SETTINGS_KEY,
  DEFAULT_CARD_COSMETICS,
  isCosmeticsUnsaved,
  readCardPicks,
  readCosmetics,
  resetCosmeticsForTests,
  resolveCosmetic,
  retryCosmeticsPersist,
  writeCardFullArt,
  writeCardPick,
  writeCosmetics,
} from "../cards/cosmetics.ts";
import {
  CARD_SETTINGS_KEY,
  DEVICE_CARD_SETTINGS,
  isCardSettingsUnsaved,
  readCardSettings,
  retryCardSettingsPersist,
  writeCardSettings,
} from "../cards/settings.ts";
import { PICKED_EMOTES_STORAGE_KEY, readEmoteSlots, resetPickedEmotesForTests, writeEmoteSlots } from "../emotes/picked.ts";
import { FX_SETTINGS_KEY } from "../fx/constants.ts";
import { DEFAULT_FX_SETTINGS, getFxSettings, resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";
import type { PlayerSettingsAccountCopy, PlayerSettingsGroup } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { COSMETIC_KINDS } from "../wire/generated/cosmetics.ts";
import {
  SETTINGS_SYNC_DEBOUNCE_MS,
  SETTINGS_SYNC_GRACE_MS,
  SETTINGS_SYNC_STORAGE_KEY,
  __resetSettingsSyncForTests,
  readSettingsSyncState,
  recordSettingsChanges,
  requestQueue,
  retrySettingsSync,
  startSettingsAccountSync,
  subscribeSettingsSyncState,
  useSettingsAccountSync,
  type SettingsAccountApi,
  type SettingsAccountSync,
} from "./accountSync.ts";
import type { SettingsGroup } from "./groups.ts";
import { SETTINGS_STORAGE_KEY, __resetSettingsForTests, isSettingsUnsaved, readSettings, retrySettingsPersist, writeSettings } from "./store.ts";

const T0 = 1_800_000_000_000;
/** How far ahead of the server's clock a fast device's runs. */
const DAY_AHEAD_MS = 86_400_000;
let wallClock = T0;
const now = (): number => wallClock;

type FakeApi = SettingsAccountApi & {
  account: Record<string, PlayerSettingsGroup>;
  load: ReturnType<typeof vi.fn>;
  save: ReturnType<typeof vi.fn>;
  /** The server's clock: a group timed after it is taken as made now. */
  serverNow: number;
  fail: boolean;
  gate: Promise<void> | null;
};

function fakeApi(initial: Record<string, PlayerSettingsGroup> = {}): FakeApi {
  const api: FakeApi = {
    account: structuredClone(initial),
    serverNow: T0 + 10 * 60_000,
    fail: false,
    gate: null,
    load: vi.fn(async () => {
      if (api.gate !== null) await api.gate;
      if (api.fail) throw new Error("offline");
      return { groups: structuredClone(api.account) } satisfies PlayerSettingsAccountCopy;
    }),
    save: vi.fn(async (_token: string, groups: Record<string, PlayerSettingsGroup>) => {
      if (api.gate !== null) await api.gate;
      if (api.fail) throw new Error("offline");
      for (const [id, sent] of Object.entries(groups)) {
        const held = api.account[id];
        const at = Math.min(sent.at, api.serverNow);
        if (held === undefined || at > held.at) api.account[id] = { at, values: structuredClone(sent.values) };
      }
      return { groups: structuredClone(api.account) } satisfies PlayerSettingsAccountCopy;
    }),
  };
  return api;
}

const started: SettingsAccountSync[] = [];
const recorders: (() => void)[] = [];

/** The page-lifetime recorder, as `App` holds it, timing with the test's clock. */
function record(): void {
  recorders.push(recordSettingsChanges(now));
}

function start(api: SettingsAccountApi): SettingsAccountSync {
  const sync = startSettingsAccountSync({ token: () => "token", api, now, debounceMs: SETTINGS_SYNC_DEBOUNCE_MS });
  started.push(sync);
  return sync;
}

async function settleSyncs(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
    for (const sync of started) await sync.settled();
  });
}

async function pass(ms: number): Promise<void> {
  await act(async () => {
    wallClock += ms;
    await vi.advanceTimersByTimeAsync(ms);
    for (const sync of started) await sync.settled();
  });
}

async function tick(ms: number): Promise<void> {
  await act(async () => {
    wallClock += ms;
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function storedClock(): Record<string, number> {
  return JSON.parse(localStorage.getItem(SETTINGS_SYNC_STORAGE_KEY) ?? "{}") as Record<string, number>;
}

/** Holds every request the api answers until the returned release; a gate set later holds the requests after the release. */
function gate(api: FakeApi): () => void {
  let open: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    open = resolve;
  });
  api.gate = held;
  return () => {
    if (api.gate === held) api.gate = null;
    open();
  };
}

function sentBy(api: FakeApi, n: number): Record<string, PlayerSettingsGroup> {
  return (api.save.mock.calls[n] as [string, Record<string, PlayerSettingsGroup>])[1];
}

async function fire(target: EventTarget, event: Event): Promise<void> {
  await act(async () => {
    target.dispatchEvent(event);
    await vi.advanceTimersByTimeAsync(0);
  });
}

async function showPage(visibility: DocumentVisibilityState): Promise<void> {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => visibility });
  await fire(document, new Event("visibilitychange"));
}

function heardPhases(): string[] {
  const heard: string[] = [];
  subscribeSettingsSyncState(() => {
    heard.push(readSettingsSyncState().phase);
  });
  return heard;
}

function probeGroup(id: string): { group: SettingsGroup; listening: Set<() => void>; applied: unknown[] } {
  const listening = new Set<() => void>();
  const applied: unknown[] = [];
  const group: SettingsGroup = {
    id,
    read: () => ({}),
    apply: (values) => {
      applied.push(values);
    },
    subscribe: (listener) => {
      listening.add(listener);
      return () => {
        listening.delete(listener);
      };
    },
  };
  return { group, listening, applied };
}

type AccountSyncModule = typeof import("./accountSync.ts");

/**
 * The module as a page load builds it, inside the test (`vi.resetModules()`): Stryker runs a load-time mutant
 * only against tests that load its module (#3518), which the file's own import is not (`audio/signatureCues.test.ts`).
 */
async function freshAccountSync(): Promise<AccountSyncModule> {
  vi.resetModules();
  return import("./accountSync.ts");
}

function newDevice(): void {
  for (const sync of started.splice(0)) sync.stop();
  __resetSettingsSyncForTests();
  localStorage.clear();
  __resetSettingsForTests();
  resetAudioSettingsForTests();
  resetFxSettingsForTests();
  resetCosmeticsForTests();
  resetPickedEmotesForTests();
}

beforeEach(() => {
  vi.useFakeTimers();
  wallClock = T0;
  localStorage.clear();
  __resetSettingsForTests();
  resetAudioSettingsForTests();
  resetFxSettingsForTests();
  resetCosmeticsForTests();
  resetPickedEmotesForTests();
  __resetSettingsSyncForTests();
});

afterEach(() => {
  cleanup();
  for (const stop of recorders.splice(0)) stop();
  for (const sync of started.splice(0)) sync.stop();
  __resetSettingsSyncForTests();
  // `showPage`'s own visibility, over jsdom's.
  Reflect.deleteProperty(document, "visibilityState");
  vi.useRealTimers();
  localStorage.clear();
  __resetSettingsForTests();
  resetAudioSettingsForTests();
  resetFxSettingsForTests();
  resetCosmeticsForTests();
  resetPickedEmotesForTests();
});

describe("R634 loading: group by group, the newer side wins", () => {
  it("R634 a new device takes up the account's groups and sends nothing back", async () => {
    const api = fakeApi({
      audio: { at: T0 - 5_000, values: { master: 0.3, muted: true, station: "lofi" } },
      gameplay: { at: T0 - 4_000, values: { dragToPlay: false, confirmEndTurn: true } },
      fx: { at: T0 - 3_000, values: { speed: 2, intensity: "low" } },
      cards: { at: T0 - 2_000, values: { animatedFoil: false } },
    });
    start(api);
    await settleSyncs();

    expect(readAudioSettings()).toMatchObject({ master: 0.3, muted: true, station: "lofi" });
    expect(readSettings()).toMatchObject({ dragToPlay: false, confirmEndTurn: true });
    expect(getFxSettings()).toMatchObject({ speed: 2, intensity: "low" });
    expect(readCardSettings().animatedFoil).toBe(false);
    expect(storedClock()).toEqual({ audio: T0 - 5_000, gameplay: T0 - 4_000, fx: T0 - 3_000, cards: T0 - 2_000 });
    expect(api.save).not.toHaveBeenCalled();
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 a change made here while signed out goes up when the account has not changed it since, and only that group", async () => {
    record();
    writeAudioSettings({ master: 0.2 });
    const changedAt = wallClock;
    expect(storedClock()).toEqual({ audio: changedAt });
    wallClock += 60_000;
    const api = fakeApi({ gameplay: { at: T0 - 9_000, values: { dragToPlay: false } } });

    start(api);
    await settleSyncs();

    expect(api.save).toHaveBeenCalledTimes(1);
    const sent = sentBy(api, 0);
    expect(Object.keys(sent)).toEqual(["audio"]);
    expect(sent["audio"]).toMatchObject({ at: changedAt, values: { master: 0.2 } });
    expect(readSettings().dragToPlay).toBe(false);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
  });

  it("R634 a stale device does not undo a newer change on the account, and a newer one here does not lose to an older one there", async () => {
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 - 8_000, gameplay: T0 - 1_000 }));
    writeAudioSettings({ master: 0.1 });
    writeSettings({ confirmEndTurn: true });
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 - 8_000, gameplay: T0 - 1_000 }));
    const api = fakeApi({
      audio: { at: T0 - 2_000, values: { master: 0.9 } },
      gameplay: { at: T0 - 6_000, values: { confirmEndTurn: false } },
    });

    start(api);
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.9);
    expect(readSettings().confirmEndTurn).toBe(true);
    expect(api.account["gameplay"]).toMatchObject({ at: T0 - 1_000, values: { confirmEndTurn: true } });
    expect(Object.keys((api.save.mock.calls[0] as [string, Record<string, unknown>])[1])).toEqual(["gameplay"]);
  });

  it("R634 values an old account sends are clamped and filtered by the store, and groups this client does not have are ignored", async () => {
    const api = fakeApi({
      audio: { at: T0 - 1_000, values: { master: 9, station: "polka", nonsense: 1 } },
      "store-from-the-future": { at: T0, values: { x: true } },
    });
    start(api);
    await settleSyncs();

    expect(readAudioSettings()).toMatchObject({ master: 1, station: "tavern" });
    expect(api.save).not.toHaveBeenCalled();
    expect(api.account["store-from-the-future"]).toBeDefined();
  });

  it("R634 an answer that is not settings changes nothing here and says so", async () => {
    const api = fakeApi();
    api.load.mockResolvedValueOnce({ groups: null } as unknown as PlayerSettingsAccountCopy);
    writeAudioSettings({ master: 0.4 });
    start(api);
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.4);
    expect(readSettingsSyncState().phase).toBe("error");
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 an answer whose groups are not an object of groups changes nothing here and says so", async () => {
    for (const groups of [[], "settings"]) {
      newDevice();
      // A change made here that the account's copy has not seen: a copy taken as empty would send it up.
      localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 - 1_000 }));
      const api = fakeApi();
      api.load.mockResolvedValueOnce({ groups } as unknown as PlayerSettingsAccountCopy);
      start(api);
      await settleSyncs();

      expect(readSettingsSyncState().phase, JSON.stringify(groups)).toBe("error");
      expect(api.save, JSON.stringify(groups)).not.toHaveBeenCalled();
    }
  });

  it("R634 a malformed group in an answer is passed over, and the well-formed ones come in", async () => {
    const api = fakeApi();
    api.load.mockResolvedValueOnce({
      groups: {
        audio: { at: T0 - 1_000, values: { master: 0.3 } },
        gameplay: { at: "soon", values: { dragToPlay: false } },
        fx: null,
        cards: { at: T0 - 1_000, values: null },
        cosmetics: { at: T0 - 1_000, values: "foil-rainbow" },
      },
    } as unknown as PlayerSettingsAccountCopy);
    start(api);
    await settleSyncs();

    expect(readSettingsSyncState().phase).toBe("saved");
    expect(readAudioSettings().master).toBe(0.3);
    expect(readSettings().dragToPlay).toBe(true);
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);
    expect(storedClock()).toEqual({ audio: T0 - 1_000 });
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 a stored clock that is not JSON, or not an object, is no change made here: the account's copy comes in", async () => {
    for (const stored of ["{", JSON.stringify([T0])]) {
      newDevice();
      localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, stored);
      const api = fakeApi({ audio: { at: T0 - 1_000, values: { master: 0.3 } } });
      start(api);
      await settleSyncs();

      expect(readAudioSettings().master, stored).toBe(0.3);
      expect(readSettingsSyncState().phase, stored).toBe("saved");
      expect(storedClock(), stored).toEqual({ audio: T0 - 1_000 });
      expect(api.save, stored).not.toHaveBeenCalled();
    }
  });

  it("R634 a stored time that is not a whole number of ms after 0 is no change made here", async () => {
    localStorage.setItem(
      SETTINGS_SYNC_STORAGE_KEY,
      JSON.stringify({ audio: T0 + 0.5, gameplay: "soon", fx: 0, cards: -5, cosmetics: 2 ** 53 }),
    );
    const api = fakeApi({
      audio: { at: T0 - 1_000, values: { master: 0.3 } },
      gameplay: { at: T0 - 1_000, values: { dragToPlay: false } },
    });
    start(api);
    await settleSyncs();

    // Never changed here, so the account's copy comes in, and nothing goes up.
    expect(readAudioSettings().master).toBe(0.3);
    expect(readSettings().dragToPlay).toBe(false);
    expect(api.save).not.toHaveBeenCalled();
    expect(storedClock()).toEqual({ audio: T0 - 1_000, gameplay: T0 - 1_000 });
  });

  it("R634 a tie changes nothing: the device keeps its values and sends nothing", async () => {
    writeAudioSettings({ master: 0.2 });
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 - 1_000 }));
    const api = fakeApi({ audio: { at: T0 - 1_000, values: { master: 0.9 } } });
    start(api);
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.2);
    expect(api.save).not.toHaveBeenCalled();
    expect(api.account["audio"]).toEqual({ at: T0 - 1_000, values: { master: 0.9 } });
  });

  it("R634 a group the account holds at time 0 still comes in where this device never changed it", async () => {
    const api = fakeApi({ audio: { at: 0, values: { master: 0.3 } } });
    start(api);
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.3);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 a change made before the account answers is stamped here at once, and loses to a later time there without being sent back", async () => {
    const api = fakeApi({ audio: { at: T0 + 5_000, values: { master: 0.9 } } });
    const release = gate(api);
    start(api);
    await tick(0);
    writeAudioSettings({ master: 0.2 });
    expect(storedClock()).toEqual({ audio: T0 });

    release();
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.9);
    expect(storedClock()).toEqual({ audio: T0 + 5_000 });
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 one request at a time: an answer that leaves a group owed waits for the next change", async () => {
    // Changed while signed out on a device a day ahead; the account holds the group at the server's now.
    writeAudioSettings({ master: 0.2 });
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 + DAY_AHEAD_MS }));
    const api = fakeApi();
    api.account["audio"] = { at: api.serverNow, values: { master: 0.9 } };
    start(api);
    await settleSyncs();

    expect(api.save).toHaveBeenCalledTimes(1);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(readAudioSettings().master).toBe(0.2);
    expect(readSettingsSyncState().phase).toBe("saved");
  });
});

describe("R8892000 a change is timed wherever it is made", () => {
  it("R8892000 a change made with no sync running beats an older one on the account and loses to a newer one", async () => {
    record();
    writeAudioSettings({ master: 0.2 });
    writeSettings({ confirmEndTurn: true });
    const api = fakeApi({
      audio: { at: T0 - 1_000, values: { master: 0.9 } },
      gameplay: { at: T0 + 1_000, values: { confirmEndTurn: false } },
    });

    start(api);
    await settleSyncs();

    expect(api.account["audio"]).toMatchObject({ at: T0, values: { master: 0.2 } });
    expect(Object.keys(sentBy(api, 0))).toEqual(["audio"]);
    expect(readSettings().confirmEndTurn).toBe(false);
    expect(storedClock()).toEqual({ audio: T0, gameplay: T0 + 1_000 });
  });

  it("R8892000 an untouched device with the recorder on adopts the account's copy, records no change and sends nothing", async () => {
    record();
    const api = fakeApi({
      audio: { at: T0 - 5_000, values: { master: 0.3 } },
      gameplay: { at: T0 - 4_000, values: { dragToPlay: false } },
      fx: { at: T0 - 3_000, values: { speed: 2 } },
      cards: { at: T0 - 2_000, values: { animatedFoil: false } },
      cosmetics: { at: T0 - 1_000, values: { foil: "foil-rainbow" } },
    });

    start(api);
    await settleSyncs();
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

    expect(readAudioSettings().master).toBe(0.3);
    expect(readCosmetics().foil).toBe("foil-rainbow");
    expect(storedClock()).toEqual({
      audio: T0 - 5_000,
      gameplay: T0 - 4_000,
      fx: T0 - 3_000,
      cards: T0 - 2_000,
      cosmetics: T0 - 1_000,
    });
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R8892000 a change is stamped once, with the recorder and a sync both listening", async () => {
    record();
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    const changedAt = wallClock;

    expect(storedClock()).toEqual({ audio: changedAt });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(sentBy(api, 0)["audio"]?.at).toBe(changedAt);
  });

  /** Each group's store, what another tab writes under its key, and how to read it here. */
  const OTHER_TAB: readonly [group: string, key: string, stored: unknown, read: () => unknown, expected: unknown][] = [
    ["gameplay", SETTINGS_STORAGE_KEY, { dragToPlay: false }, () => readSettings().dragToPlay, false],
    ["audio", AUDIO_SETTINGS_KEY, { master: 0.3 }, () => readAudioSettings().master, 0.3],
    ["fx", FX_SETTINGS_KEY, { speed: 2 }, () => getFxSettings().speed, 2],
    ["cards", CARD_SETTINGS_KEY, { animatedFoil: false }, () => readCardSettings().animatedFoil, false],
    ["cosmetics", COSMETICS_SETTINGS_KEY, { foil: "foil-rainbow" }, () => readCosmetics().foil, "foil-rainbow"],
    ["emotes", PICKED_EMOTES_STORAGE_KEY, { voice1: "oops" }, readEmoteSlots, { voice1: "oops" }],
  ];

  async function otherTabWrites(key: string | null, stored: unknown): Promise<void> {
    const newValue = stored === null ? null : JSON.stringify(stored);
    if (key === null) localStorage.clear();
    else if (newValue !== null) localStorage.setItem(key, newValue);
    await fire(window, new StorageEvent("storage", { key, newValue }));
  }

  for (const [group, key, stored, read, expected] of OTHER_TAB) {
    for (const syncing of [false, true]) {
      it(`R8892000 another tab's write is taken in but is no change here, ${syncing ? "with" : "without"} a sync running: ${group}`, async () => {
        record();
        readCosmetics();
        const api = fakeApi();
        if (syncing) {
          start(api);
          await settleSyncs();
        }

        await otherTabWrites(key, stored);
        await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

        expect(read()).toEqual(expected);
        expect(storedClock()).toEqual({});
        expect(api.save).not.toHaveBeenCalled();
      });
    }
  }

  it("R634 a hand of emotes the server keeps out stays picked on this device and is not sent again", async () => {
    const mine = { voice1: "greetings", voice2: "oops", voice3: "threaten", emoji1: "sob", emoji2: "yawn", emoji3: "laugh", emoji4: "angry", emoji5: "popcorn" };
    const api = fakeApi();
    // The server's `filter_emotes_group`: the stored hand, here none, at the time sent.
    api.save.mockImplementation(async (_token: string, groups: Record<string, PlayerSettingsGroup>) => ({
      groups: { emotes: { at: groups["emotes"]!.at, values: {} } },
    }));
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeEmoteSlots(mine);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    await act(async () => void window.dispatchEvent(new Event("pagehide")));

    expect(api.save).toHaveBeenCalledTimes(1);
    expect(sentBy(api, 0)["emotes"]?.values).toEqual(mine);
    expect(readEmoteSlots()).toEqual(mine);
  });

  it("R8892000 another tab clearing the storage is no change here", async () => {
    record();
    readCosmetics();
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await otherTabWrites(null, null);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

    expect(storedClock()).toEqual({});
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R8892000 a time another tab gave a change while the load is out is read before the account's copy is weighed", async () => {
    const api = fakeApi({ audio: { at: T0 - 1_000, values: { master: 0.9 } } });
    const release = gate(api);
    start(api);
    await tick(0);

    // The other tab changes the audio and times it; this one's store takes it, stamping nothing.
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 }));
    await otherTabWrites(AUDIO_SETTINGS_KEY, { master: 0.2 });
    release();
    await settleSyncs();

    expect(readAudioSettings().master).toBe(0.2);
    expect(api.account["audio"]).toMatchObject({ at: T0, values: { master: 0.2 } });
  });

  it("R8892000 a change made after another tab's later one is timed after it, with no sync running", () => {
    record();
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 + 9_000 }));
    writeAudioSettings({ master: 0.2 });

    expect(storedClock()).toEqual({ audio: T0 + 9_001 });
  });

  it("R8892000 a change the device refused to keep, made with no sync running, still goes up once one starts", async () => {
    record();
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    try {
      writeAudioSettings({ master: 0.2 });
      const changedAt = wallClock;
      wallClock += 1_000;
      const api = fakeApi();
      start(api);
      await settleSyncs();

      expect(sentBy(api, 0)["audio"]).toMatchObject({ at: changedAt, values: { master: 0.2 } });
    } finally {
      spy.mockRestore();
      retryAudioSettingsPersist();
    }
  });
});

describe("R634 after the load, each change is sent as it happens", () => {
  it("R634 a burst of changes is one request after the debounce, with the whole group and the time of the last change", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    expect(api.save).not.toHaveBeenCalled();

    await pass(1_000);
    writeAudioSettings({ master: 0.1 });
    await pass(100);
    writeAudioSettings({ master: 0.2 });
    await pass(100);
    writeAudioSettings({ master: 0.3, muted: true });
    expect(api.save).not.toHaveBeenCalled();
    const lastChange = wallClock;

    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).toHaveBeenCalledTimes(1);
    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(sent["audio"]?.at).toBe(lastChange);
    expect(sent["audio"]?.values).toMatchObject({ master: 0.3, muted: true, station: "tavern" });
    expect(Object.keys(sent)).toEqual(["audio"]);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.3 });
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 changes in different stores go up together, each with its own time", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    setFxSettings({ speed: 2 });
    await pass(50);
    writeCardSettings({ animatedFoil: false });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent).sort()).toEqual(["cards", "fx"]);
    expect(sent["fx"]?.at).toBeLessThan(sent["cards"]?.at ?? 0);
  });

  it("R2718000 Set watermarks stays on the device: the account's copy never sets it, turning it off sends nothing, and the cards group never carries it", async () => {
    const api = fakeApi({ cards: { at: T0 - 2_000, values: { animatedFoil: false, setWatermarks: false } } });
    start(api);
    await settleSyncs();
    // The account's copy took what the account keeps, and left the device's own alone.
    expect(readCardSettings().animatedFoil).toBe(false);
    expect(readCardSettings().setWatermarks).toBe(true);
    expect(api.save).not.toHaveBeenCalled();

    await pass(1_000);
    writeCardSettings({ setWatermarks: false });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(readCardSettings().setWatermarks).toBe(false);
    expect(api.save).not.toHaveBeenCalled();

    writeCardSettings({ hoverPreviews: false });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["cards"]);
    expect(sent["cards"]?.values).toEqual({ hoverPreviews: false, animatedFoil: false, fullArt: true, opponentCosmetics: true, boardNames: "artFirst", boardDefaultLooks: false });
    expect(sent["cards"]?.values).not.toHaveProperty("setWatermarks");
    expect(DEVICE_CARD_SETTINGS).toEqual(["setWatermarks", "rarityFoil", "deviceTilt"]);
  });

  it("R2721000 Rarity foil stays on the device: the account's copy never turns it on, turning it on sends nothing, and the cards group never carries it", async () => {
    const api = fakeApi({ cards: { at: T0 - 2_000, values: { animatedFoil: false, rarityFoil: true } } });
    start(api);
    await settleSyncs();
    // The account's copy took what the account keeps, and left the device's own at its default.
    expect(readCardSettings().animatedFoil).toBe(false);
    expect(readCardSettings().rarityFoil).toBe(false);
    expect(api.save).not.toHaveBeenCalled();

    await pass(1_000);
    writeCardSettings({ rarityFoil: true });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(readCardSettings().rarityFoil).toBe(true);
    expect(api.save).not.toHaveBeenCalled();

    writeCardSettings({ hoverPreviews: false });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["cards"]);
    expect(sent["cards"]?.values).toEqual({ hoverPreviews: false, animatedFoil: false, fullArt: true, opponentCosmetics: true, boardNames: "artFirst", boardDefaultLooks: false });
    expect(sent["cards"]?.values).not.toHaveProperty("rarityFoil");
    expect(readCardSettings().rarityFoil).toBe(true);
  });

  it("R3344001 Tilt with my phone stays on the device: the account's copy never turns it on, turning it on sends nothing, and the cards group never carries it", async () => {
    const api = fakeApi({ cards: { at: T0 - 2_000, values: { animatedFoil: false, deviceTilt: true } } });
    start(api);
    await settleSyncs();
    expect(readCardSettings().animatedFoil).toBe(false);
    expect(readCardSettings().deviceTilt).toBe(false);
    expect(api.save).not.toHaveBeenCalled();

    await pass(1_000);
    writeCardSettings({ deviceTilt: true });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(readCardSettings().deviceTilt).toBe(true);
    expect(api.save).not.toHaveBeenCalled();

    writeCardSettings({ hoverPreviews: false });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(sent["cards"]?.values).not.toHaveProperty("deviceTilt");
    expect(readCardSettings().deviceTilt).toBe(true);
  });

  it("R1295000 the card cosmetics go up as their own group and come back on a new device", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeCosmetics({ foil: "foil-rainbow", border: "border-bone" });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["cosmetics"]);
    expect(sent["cosmetics"]?.values).toEqual({ ...DEFAULT_CARD_COSMETICS, foil: "foil-rainbow", border: "border-bone" });

    // A new device: nothing of this one's, and the account's copy to load.
    for (const sync of started.splice(0)) sync.stop();
    __resetSettingsSyncForTests();
    localStorage.clear();
    resetCosmeticsForTests();
    expect(readCosmetics()).toEqual(DEFAULT_CARD_COSMETICS);
    start(fakeApi(api.account));
    await settleSyncs();
    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, foil: "foil-rainbow", border: "border-bone" });
  });

  it("R7862003 Match me against player bots goes up in the gameplay group, under the key the server reads, and comes back on a new device", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeSettings({ matchPlayerBots: true });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["gameplay"]);
    // `MATCH_PLAYER_BOTS_GROUP` and `MATCH_PLAYER_BOTS_KEY` in crates/shared/src/bot_people.rs.
    expect(sent["gameplay"]?.values).toMatchObject({ matchPlayerBots: true });

    newDevice();
    expect(readSettings().matchPlayerBots).toBe(false);
    start(fakeApi(api.account));
    await settleSyncs();
    expect(readSettings().matchPlayerBots).toBe(true);
  });

  it("R1297000 the deck slots ride the cosmetics group", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeCosmetics({ table: "table-felt", cardBack: "card-back-blueprint" });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["cosmetics"]);
    expect(sent["cosmetics"]?.values).toEqual({ ...DEFAULT_CARD_COSMETICS, table: "table-felt", cardBack: "card-back-blueprint" });

    for (const sync of started.splice(0)) sync.stop();
    __resetSettingsSyncForTests();
    localStorage.clear();
    resetCosmeticsForTests();
    start(fakeApi(api.account));
    await settleSyncs();
    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, table: "table-felt", cardBack: "card-back-blueprint" });
  });

  it("R1655000 the picks of each card stay on the device: never the cosmetics group, never a settings request", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeCardPick("core-004", "foil", "foil-rainbow");
    writeCardPick("core-004", "border", "border-bone");
    writeCardFullArt("core-004", true);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(api.save).not.toHaveBeenCalled();
    expect(readCardPicks("core-004")).toEqual({ foil: "foil-rainbow", border: "border-bone", fullArt: true });

    writeCosmetics({ foil: "foil-holo-sweep" });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    const sent = (api.save.mock.calls[0] as [string, Record<string, PlayerSettingsGroup>])[1];
    expect(Object.keys(sent)).toEqual(["cosmetics"]);
    expect(Object.keys(sent["cosmetics"]?.values ?? {}).sort()).toEqual([...COSMETIC_KINDS].sort());
    expect(JSON.stringify(sent)).not.toMatch(/core-004|fullArt/);
    expect(JSON.stringify(api.account)).not.toMatch(/core-004|fullArt/);

    for (const sync of started.splice(0)) sync.stop();
    __resetSettingsSyncForTests();
    localStorage.clear();
    resetCosmeticsForTests();
    start(fakeApi(api.account));
    await settleSyncs();
    expect(readCosmetics().foil).toBe("foil-holo-sweep");
    expect(readCardPicks("core-004")).toEqual({});
  });

  it("R1295000 an id this client does not know comes in, is kept and draws as its kind's default", async () => {
    const api = fakeApi({ cosmetics: { at: T0 - 1_000, values: { foil: "foil-unknown", border: "border-wood" } } });
    start(api);
    await settleSyncs();

    expect(readCosmetics()).toEqual({ ...DEFAULT_CARD_COSMETICS, foil: "foil-unknown", border: "border-wood" });
    expect(resolveCosmetic("foil", readCosmetics().foil)).toBe(DEFAULT_CARD_COSMETICS.foil);
    // Adopted, not changed: nothing goes back up to overwrite the newer client's pick.
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 takes the account's values in without sending them back: adopting is not a change", async () => {
    const api = fakeApi({ audio: { at: T0 - 100, values: { master: 0.6 } } });
    start(api);
    await settleSyncs();
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

    expect(readAudioSettings().master).toBe(0.6);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 keeps one request in flight: a change made meanwhile is sent when the first answers", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    let release: () => void = () => undefined;
    api.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    await tick(1_000);
    writeAudioSettings({ master: 0.1 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);

    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).toHaveBeenCalledTimes(1);

    api.gate = null;
    release();
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readAudioSettings().master).toBe(0.2);
  });

  it("R634 a reset is a change like any other: the defaults go up", async () => {
    const api = fakeApi({ audio: { at: T0 - 100, values: { master: 0.1 } } });
    start(api);
    await settleSyncs();
    expect(readAudioSettings().master).toBe(0.1);

    await pass(1_000);
    writeAudioSettings({ master: 0.8 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.account["audio"]?.values).toMatchObject({ master: 0.8 });
  });

  it("R634 a sync started without a debounce of its own sends a change SETTINGS_SYNC_DEBOUNCE_MS after it", async () => {
    const api = fakeApi();
    started.push(startSettingsAccountSync({ token: () => "token", api, now }));
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS - 1);
    expect(api.save).not.toHaveBeenCalled();
    await pass(1);
    expect(api.save).toHaveBeenCalledTimes(1);
  });

  it("R634 each change waits the debounce afresh, so a dragged slider is one request", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS - 1);
    writeAudioSettings({ master: 0.3 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS - 1);
    expect(api.save).not.toHaveBeenCalled();
    await pass(1);
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(sentBy(api, 0)["audio"]?.values).toMatchObject({ master: 0.3 });
  });

  it("R634 each request sends only the groups changed since the last one", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    setFxSettings({ speed: 2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).toHaveBeenCalledTimes(2);
    expect(Object.keys(sentBy(api, 0))).toEqual(["audio"]);
    expect(Object.keys(sentBy(api, 1))).toEqual(["fx"]);
  });

  it("R634 a change to a group the account holds at a time ahead of this device's clock is stamped after it, so the account takes it", async () => {
    const api = fakeApi({ audio: { at: T0 + 5_000, values: { master: 0.9 } } });
    start(api);
    await settleSyncs();
    expect(readAudioSettings().master).toBe(0.9);

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(sentBy(api, 0)["audio"]?.at).toBe(T0 + 5_000 + 1);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readAudioSettings().master).toBe(0.2);
  });

  it("R634 another tab's later change to a group keeps its time on the device's clock", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    // Another tab changed the effects later than anything here.
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ ...storedClock(), fx: T0 + 9_000 }));
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });

    expect(storedClock()).toEqual({ audio: T0 + 1_000, fx: T0 + 9_000 });
  });

  it("R634 the answer is reconciled again: a group it leaves out stays owed for the next send, and another device's later group comes in", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    let answer: () => void = () => undefined;
    api.save.mockImplementationOnce(async () => {
      await new Promise<void>((resolve) => {
        answer = resolve;
      });
      return { groups: { fx: { at: T0 + 9_000, values: { speed: 2 } } } } satisfies PlayerSettingsAccountCopy;
    });
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    // The page hides while the request is out, with nothing more owed: nothing is queued behind it.
    await fire(window, new Event("pagehide"));

    answer();
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("saved");
    expect(getFxSettings().speed).toBe(2);
    expect(api.save).toHaveBeenCalledTimes(1);

    await fire(window, new Event("pagehide"));
    await settleSyncs();
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(Object.keys(sentBy(api, 1))).toEqual(["audio"]);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
  });
});

describe("R634 R1758000 the page hiding, showing and coming back online", () => {
  it("R634 a page that hides sends what is owed at once, in place of its debounce: a failure there waits for a retry", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    api.fail = true;

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await fire(window, new Event("pagehide"));
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(readSettingsSyncState().phase).toBe("error");

    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).toHaveBeenCalledTimes(1);
  });

  it("R634 a page that hides before the account's copy ever answered sends and loads nothing", async () => {
    const api = fakeApi();
    api.fail = true;
    start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await fire(window, new Event("pagehide"));
    await settleSyncs();

    expect(api.load).toHaveBeenCalledTimes(1);
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 a page that goes hidden sends what is owed at once", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await showPage("hidden");
    await settleSyncs();

    expect(api.save).toHaveBeenCalledTimes(1);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
  });

  it("R1758000 a page shown again after a failed load loads the account's copy at once", async () => {
    const api = fakeApi({ audio: { at: T0 - 1_000, values: { master: 0.3 } } });
    api.fail = true;
    start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    api.fail = false;
    await showPage("visible");
    await settleSyncs();

    expect(api.load).toHaveBeenCalledTimes(2);
    expect(readAudioSettings().master).toBe(0.3);
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 a page shown or coming online with nothing failed leaves a change to its debounce", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await showPage("visible");
    await fire(window, new Event("online"));
    expect(api.save).not.toHaveBeenCalled();

    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
  });
});

describe("R9031000 a settings save outlives its page", () => {
  it("R9031000 a change followed at once by pagehide, or by the page going hidden, is sent with keepalive", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await fire(window, new Event("pagehide"));
    await settleSyncs();
    expect(api.save.mock.calls.map((call) => call[2] as unknown)).toEqual([{ keepalive: true }]);

    await pass(1_000);
    writeAudioSettings({ master: 0.3 });
    await showPage("hidden");
    await settleSyncs();
    expect(api.save.mock.calls.map((call) => call[2] as unknown)).toEqual([{ keepalive: true }, { keepalive: true }]);
  });

  it("R9031000 a settings save already out when the page hides was itself sent with keepalive", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    await pass(1_000);
    const release = gate(api);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);

    await fire(window, new Event("pagehide"));
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(api.save.mock.calls[0]?.[2]).toEqual({ keepalive: true });

    release();
    await settleSyncs();
  });
});

describe("R634 a request that fails is dropped, and the device keeps what it has", () => {
  it("R634 a failed send leaves the setting in force, says so, and goes again on the player's retry", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();

    api.fail = true;
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(readAudioSettings().master).toBe(0.2);
    expect(readSettingsSyncState().phase).toBe("error");
    expect(api.account["audio"]).toBeUndefined();

    api.fail = false;
    sync.retry();
    await settleSyncs();

    expect(readSettingsSyncState().phase).toBe("saved");
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
  });

  it("R634 a load that fails is tried again by retry, and a change made meanwhile is not lost", async () => {
    const api = fakeApi({ gameplay: { at: T0 - 100, values: { dragToPlay: false } } });
    api.fail = true;
    const sync = start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).not.toHaveBeenCalled();

    api.fail = false;
    sync.retry();
    await settleSyncs();

    expect(readSettings().dragToPlay).toBe(false);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 after a failed first load, the next change loads the account's copy and sends what is owed", async () => {
    const api = fakeApi({ gameplay: { at: T0 - 100, values: { dragToPlay: false } } });
    api.fail = true;
    start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    api.fail = false;
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS - 1);
    expect(api.load).toHaveBeenCalledTimes(1);
    await pass(1);

    expect(api.load).toHaveBeenCalledTimes(2);
    expect(readSettings().dragToPlay).toBe(false);
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 a change made while the first load is out is sent after its answer, once", async () => {
    const api = fakeApi();
    const release = gate(api);
    start(api);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).not.toHaveBeenCalled();

    release();
    await settleSyncs();
    expect(api.load).toHaveBeenCalledTimes(1);
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readSettingsSyncState().phase).toBe("saved");
  });

  it("R634 coming back online sends what a failure left owed", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    api.fail = true;
    await pass(1_000);
    writeAudioSettings({ master: 0.5 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(readSettingsSyncState().phase).toBe("error");

    api.fail = false;
    await act(async () => {
      window.dispatchEvent(new Event("online"));
      await vi.advanceTimersByTimeAsync(0);
      for (const sync of started) await sync.settled();
    });

    expect(api.account["audio"]?.values).toMatchObject({ master: 0.5 });
  });

  it("R1758000 a send that fails after one that went through says so", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();

    const release = gate(api);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    // A change while the first is out goes next, and that one fails.
    writeAudioSettings({ master: 0.3 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    api.save.mockRejectedValueOnce(new Error("offline"));
    release();
    await settleSyncs();

    expect(api.save).toHaveBeenCalledTimes(2);
    expect(readSettingsSyncState().phase).toBe("error");
    expect(readAudioSettings().master).toBe(0.3);
  });

  it("R1758000 Try again while a request is out waits for it, then sends what is owed", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();

    const release = gate(api);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    writeAudioSettings({ master: 0.3 });
    sync.retry();
    await tick(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).toHaveBeenCalledTimes(1);

    release();
    await settleSyncs();
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.3 });
  });

  it("R1758000 Try again sends at once in place of a change's debounce, not as well", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();
    api.fail = true;

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    writeAudioSettings({ master: 0.3 });
    sync.retry();
    await settleSyncs();
    expect(api.save).toHaveBeenCalledTimes(2);

    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 2);
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(readSettingsSyncState().phase).toBe("error");
  });

  it("R1758000 Try again with no sync running does nothing", () => {
    expect(() => {
      retrySettingsSync();
    }).not.toThrow();
    expect(readSettingsSyncState().phase).toBe("signedOut");
  });
});

describe("R1758000 the sync's phase, as the settings dialog reads it", () => {
  it("R1758000 a listener hears each new phase once, and nothing once it unsubscribes", async () => {
    // A change made while signed out: the load's own send says syncing again, which is no news.
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ audio: T0 - 1_000 }));
    const api = fakeApi();
    const heard: string[] = [];
    const unsubscribe = subscribeSettingsSyncState(() => {
      heard.push(readSettingsSyncState().phase);
    });
    start(api);
    await settleSyncs();
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(heard).toEqual(["syncing", "saved"]);

    unsubscribe();
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(2);
    expect(heard).toEqual(["syncing", "saved"]);
  });

  it("R1758000 a page load starts with nothing syncing", async () => {
    const fresh = await freshAccountSync();
    expect(fresh.readSettingsSyncState()).toEqual({ phase: "signedOut" });
  });

  it("R634 a page load keeps the device's clock under jackioh.settings.sync.v1", async () => {
    const fresh = await freshAccountSync();
    expect(fresh.SETTINGS_SYNC_STORAGE_KEY).toBe("jackioh.settings.sync.v1");
  });

  it("R634 the default API reads the account's copy with GET /api/settings and sends groups with PUT", async () => {
    const fresh = await freshAccountSync();
    const copy = { groups: { audio: { at: T0, values: { master: 0.5 } } } } satisfies PlayerSettingsAccountCopy;
    const fetch = vi.fn(async (_url: string, _init?: RequestInit) => new Response(JSON.stringify({ settings: copy }), { status: 200 }));
    vi.stubGlobal("fetch", fetch);
    try {
      await expect(fresh.settingsAccountApi.load("tok")).resolves.toEqual(copy);
      await expect(fresh.settingsAccountApi.save("tok", copy.groups)).resolves.toEqual(copy);
    } finally {
      vi.unstubAllGlobals();
    }
    expect(fetch.mock.calls.map(([url, init]) => [new URL(url).pathname, init?.method, init?.body])).toEqual([
      ["/api/settings", "GET", undefined],
      ["/api/settings", "PUT", JSON.stringify({ groups: copy.groups })],
    ]);
  });
  it("R634 after a failed load, the next change loads again and sends it", async () => {
    // #5675 (docs/implicit-states.md §22, M4): a change made after the first load failed, with no retry or
    // reconnect; R634 has the next change send what is owed.
    const api = fakeApi();
    api.fail = true;
    start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    api.fail = false;
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.load).toHaveBeenCalledTimes(2);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readSettingsSyncState().phase).toBe("saved");
  });
});

describe("R634 a device whose clock runs ahead cannot pin its settings", () => {
  it("R634 takes the server's earlier time for a group it kept with this device's values, and stops sending it", async () => {
    const api = fakeApi();
    api.serverNow = T0 + 60_000;
    start(api);
    await settleSyncs();

    // This device's clock is a day ahead of the server's.
    wallClock = T0 + 86_400_000;
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).toHaveBeenCalledTimes(1);
    expect(api.account["audio"]?.at).toBe(T0 + 60_000);
    expect(storedClock()["audio"]).toBe(T0 + 60_000);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 5);
    expect(api.save).toHaveBeenCalledTimes(1);
  });

  it("R634 a change made while a write is out reaches the account even when this device's clock runs ahead", async () => {
    // #5675 (docs/implicit-states.md §22, M8): guards against the first answer lowering the group to the server's
    // time although a newer change had stamped it, so the second write tied and was dropped.
    const api = fakeApi();
    // The server's clock moves on between writes: each one is a second after the last.
    Object.defineProperty(api, "serverNow", { get: () => T0 + 60_000 + api.save.mock.calls.length * 1_000 });
    start(api);
    await settleSyncs();

    wallClock = T0 + 86_400_000;
    let release: () => void = () => undefined;
    api.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    writeAudioSettings({ master: 0.1 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    writeAudioSettings({ master: 0.2 });

    api.gate = null;
    release();
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).toHaveBeenCalledTimes(2);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    expect(readAudioSettings().master).toBe(0.2);
  });

  /** A device a day ahead changes its audio, and the account answers at its own earlier time with `kept`'s values. */
  async function answeredEarlierWith(kept: (mine: PlayerSettingsGroup["values"]) => PlayerSettingsGroup["values"]): Promise<FakeApi> {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    wallClock = T0 + DAY_AHEAD_MS;
    api.save.mockImplementationOnce(async (_token: string, groups: Record<string, PlayerSettingsGroup>) => ({
      groups: { audio: { at: api.serverNow, values: kept(groups["audio"]?.values ?? {}) } },
    }));
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    return api;
  }

  for (const [kept, other] of [
    ["one value of its own", (mine: PlayerSettingsGroup["values"]) => ({ ...mine, master: 0.9 })],
    ["only some of this device's values", (mine: PlayerSettingsGroup["values"]) => Object.fromEntries(Object.entries(mine).filter(([key]) => key !== "station"))],
  ] as const) {
    it(`R634 an answer at the server's earlier time with ${kept} keeps the device's time, and the group goes again`, async () => {
      const api = await answeredEarlierWith(other);

      expect(storedClock()["audio"]).toBe(T0 + DAY_AHEAD_MS);
      await fire(window, new Event("pagehide"));
      await settleSyncs();
      expect(api.save).toHaveBeenCalledTimes(2);
      expect(sentBy(api, 1)["audio"]).toMatchObject({ at: T0 + DAY_AHEAD_MS, values: { master: 0.2 } });
    });
  }

  it("R634 a group changed again while its send is out keeps its own time, so the change goes up rather than tie the server's", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    wallClock = T0 + DAY_AHEAD_MS;
    const release = gate(api);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);

    await tick(1_000);
    writeAudioSettings({ master: 0.3 });
    release();
    await settleSyncs();
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.2 });
    api.serverNow += 1_000;
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).toHaveBeenCalledTimes(2);
    expect(sentBy(api, 1)["audio"]?.at).toBeGreaterThan(api.serverNow);
    expect(api.account["audio"]?.values).toMatchObject({ master: 0.3 });
    expect(readAudioSettings().master).toBe(0.3);
    expect(storedClock()["audio"]).toBe(api.serverNow);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 5);
    expect(api.save).toHaveBeenCalledTimes(2);
  });

  it("R634 another tab's later change made while a send is out keeps its time once the account answers at the time sent", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    await tick(1_000);
    const release = gate(api);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    const sentAt = sentBy(api, 0)["audio"]?.at ?? 0;

    // Another tab changes the audio later while the request is out; the account keeps this one's at the time sent.
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ ...storedClock(), audio: sentAt + 5_000 }));
    release();
    await settleSyncs();

    expect(api.account["audio"]?.at).toBe(sentAt);
    expect(storedClock()["audio"]).toBe(sentAt + 5_000);
  });

  it("R634 a group held at the server's earlier time still takes another tab's later change", async () => {
    const api = fakeApi();
    api.serverNow = T0 + 60_000;
    start(api);
    await settleSyncs();
    wallClock = T0 + DAY_AHEAD_MS;
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(storedClock()["audio"]).toBe(T0 + 60_000);

    // Another tab changes the audio later still; this one's next change keeps that tab's time.
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify({ ...storedClock(), audio: T0 + DAY_AHEAD_MS + 5_000 }));
    setFxSettings({ speed: 2 });
    expect(storedClock()["audio"]).toBe(T0 + DAY_AHEAD_MS + 5_000);
  });
});

describe("R6984000 a choice the device refused to keep, as the account sync sees it", () => {
  function breakWrites(): () => void {
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    return () => {
      spy.mockRestore();
    };
  }

  /** One refused change in each store that says so: game settings, audio, card settings and card looks. */
  function refusedChanges(): void {
    writeSettings({ hoverPreviews: false });
    writeAudioSettings({ master: 0.1 });
    writeCardSettings({ animatedFoil: false });
    writeCosmetics({ border: "border-bone" });
    expect([isSettingsUnsaved(), isAudioSettingsUnsaved(), isCardSettingsUnsaved(), isCosmeticsUnsaved()]).toEqual([
      true,
      true,
      true,
      true,
    ]);
  }

  /** Keeps every refused store again, with storage working, so no refusal outlives the test. */
  function keepAll(): boolean[] {
    return [retrySettingsPersist(), retryAudioSettingsPersist(), retryCardSettingsPersist(), retryCosmeticsPersist()];
  }

  // docs/implicit-states.md M18
  it("R6984000 a change the device refused to keep still goes up to the account", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    await pass(1_000);

    const restore = breakWrites();
    try {
      refusedChanges();
      await pass(SETTINGS_SYNC_DEBOUNCE_MS);
      expect(api.save).toHaveBeenCalledTimes(1);
      expect(Object.keys(sentBy(api, 0)).sort()).toEqual(["audio", "cards", "cosmetics", "gameplay"]);
      expect(api.account["gameplay"]?.values).toMatchObject({ hoverPreviews: false });
      expect(api.account["audio"]?.values).toMatchObject({ master: 0.1 });
      expect(api.account["cards"]?.values).toMatchObject({ animatedFoil: false });
      expect(api.account["cosmetics"]?.values).toMatchObject({ border: "border-bone" });
      expect(readSettingsSyncState().phase).toBe("saved");
    } finally {
      restore();
    }
    expect(keepAll()).toEqual([true, true, true, true]);
  });

  // docs/implicit-states.md M19
  it("R6984000 a kept Try again is not a change: nothing more goes to the account", async () => {
    const api = fakeApi();
    start(api);
    await settleSyncs();
    await pass(1_000);

    const restore = breakWrites();
    try {
      refusedChanges();
      await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    } finally {
      restore();
    }
    expect(api.save).toHaveBeenCalledTimes(1);
    const clock = storedClock();

    await pass(1_000);
    expect(keepAll()).toEqual([true, true, true, true]);
    expect([isSettingsUnsaved(), isAudioSettingsUnsaved(), isCardSettingsUnsaved(), isCosmeticsUnsaved()]).toEqual([
      false,
      false,
      false,
      false,
    ]);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);
    expect(api.save, "the card settings' retry tells its store's subscribers, but the cards group sees no change").toHaveBeenCalledTimes(1);
    expect(storedClock(), "nothing restamped").toEqual(clock);
  });
});

describe("R634 stopping", () => {
  it("R634 stop ends the listening: later changes send nothing and an answer in flight is ignored", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();

    sync.stop();
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 stop drops the send a change made before it was waiting for", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    sync.stop();
    await pass(SETTINGS_SYNC_DEBOUNCE_MS * 3);

    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 stop ignores the answer to the load in flight", async () => {
    const api = fakeApi({ audio: { at: T0 - 1_000, values: { master: 0.3 } } });
    const release = gate(api);
    const sync = start(api);
    await tick(0);
    sync.stop();
    release();
    await settleSyncs();

    expect(readAudioSettings().master).toBe(DEFAULT_AUDIO_SETTINGS.master);
    expect(storedClock()).toEqual({});
    expect(api.save).not.toHaveBeenCalled();
  });

  it("R634 stop ignores the answer to a save in flight", async () => {
    const api = fakeApi();
    const sync = start(api);
    await settleSyncs();

    const release = gate(api);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    expect(readSettingsSyncState().phase).toBe("syncing");
    api.account["fx"] = { at: wallClock + 1_000, values: { speed: 2 } };
    sync.stop();
    release();
    await settleSyncs();

    expect(getFxSettings().speed).toBe(DEFAULT_FX_SETTINGS.speed);
    expect(storedClock()["fx"]).toBeUndefined();
  });

  it("R1758000 Try again on a stopped sync does nothing", async () => {
    const api = fakeApi();
    api.fail = true;
    const sync = start(api);
    await settleSyncs();
    expect(readSettingsSyncState().phase).toBe("error");

    sync.stop();
    api.fail = false;
    sync.retry();
    await settleSyncs();
    expect(api.load).toHaveBeenCalledTimes(1);
  });

  it("R634 stop lets go of every store and page listener it took", () => {
    const probe = probeGroup("probe");
    const listens = [vi.spyOn(document, "addEventListener"), vi.spyOn(window, "addEventListener")];
    const unlistens = [vi.spyOn(document, "removeEventListener"), vi.spyOn(window, "removeEventListener")];
    try {
      const sync = startSettingsAccountSync({ token: () => "token", api: fakeApi(), groups: [probe.group], now });
      started.push(sync);
      expect(probe.listening.size).toBe(1);
      expect(listens.map((spy) => spy.mock.calls.map(([type]) => type))).toEqual([["visibilitychange"], ["pagehide", "online"]]);

      sync.stop();
      expect(probe.listening.size).toBe(0);
      expect(unlistens.map((spy) => spy.mock.calls)).toEqual(listens.map((spy) => spy.mock.calls));
    } finally {
      for (const spy of [...listens, ...unlistens]) spy.mockRestore();
    }
  });

  it("R634 settled answers only once no request is out", async () => {
    const api = fakeApi();
    const release = gate(api);
    const sync = start(api);
    let settled = false;
    void sync.settled().then(() => {
      settled = true;
    });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(settled).toBe(false);

    release();
    await settleSyncs();
    expect(settled).toBe(true);
  });
});

describe("R634 the hook: one sync for the page, only for an active account", () => {
  function ready(profileId: string, status: "active" | "pending" | "banned" = "active", token = "tok"): Account {
    return { kind: "ready", token, me: { profile: { id: profileId, status } } } as unknown as Account;
  }

  function Screen({ account, api }: { account: Account; api: SettingsAccountApi }) {
    useSettingsAccountSync(account, api);
    return null;
  }

  it("R634 syncs for an active account, once however many screens ask, and sends nothing for a pending, banned or signed-out one", async () => {
    const api = fakeApi();
    for (const account of [
      ready("p1", "pending"),
      ready("p1", "banned"),
      { kind: "anonymous" } as unknown as Account,
      { kind: "loading" } as unknown as Account,
    ]) {
      const view = render(<Screen account={account} api={api} />);
      await settleSyncs();
      view.unmount();
    }
    expect(api.load).not.toHaveBeenCalled();

    const first = render(<Screen account={ready("p1")} api={api} />);
    const second = render(<Screen account={ready("p1")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(api.load).toHaveBeenCalledTimes(1);

    first.unmount();
    second.unmount();
  });

  it("R634 survives a move between screens, stops a moment after the last one leaves, and restarts for another profile", async () => {
    const api = fakeApi();
    const one = render(<Screen account={ready("p1")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    one.unmount();
    // The next screen mounts before the grace runs out: the same sync carries on.
    const two = render(<Screen account={ready("p1")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTINGS_SYNC_GRACE_MS * 2);
    });
    expect(api.load).toHaveBeenCalledTimes(1);
    expect(readSettingsSyncState().phase).toBe("saved");

    two.unmount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SETTINGS_SYNC_GRACE_MS + 1);
    });
    expect(readSettingsSyncState().phase).toBe("signedOut");

    const another = render(<Screen account={ready("p2")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(api.load).toHaveBeenCalledTimes(2);
    another.unmount();
  });

  it("R9031000 a screen's sync passes keepalive through to its api", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save.mock.calls.map((call) => call[2] as unknown)).toEqual([{ keepalive: true }]);
    view.unmount();
  });

  it("R634 uses the screen's current token for each request", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    view.rerender(<Screen account={ready("p1", "active", "renewed")} api={api} />);
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.load.mock.calls[0]?.[0]).toBe("first");
    expect(api.save.mock.calls[0]?.[0]).toBe("renewed");
    view.unmount();
  });

  it("R8892000 when the last screen to join leaves, the sync uses the token of the one that stays", async () => {
    const api = fakeApi();
    const stays = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    const leaves = render(<Screen account={ready("p1", "active", "gate")} api={api} />);
    await settleSyncs();
    leaves.unmount();
    stays.rerender(<Screen account={ready("p1", "active", "renewed")} api={api} />);

    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save.mock.calls.map(([token]) => token as string)).toEqual(["renewed"]);

    // Signed out on the screen that stays: its token is gone, and nothing goes with the one that left.
    writeAudioSettings({ master: 0.3 });
    stays.rerender(<Screen account={{ kind: "anonymous" } as unknown as Account} api={api} />);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    stays.unmount();
  });

  it("R634 signing out sends nothing, even a change made just before", async () => {
    // #5675 (docs/implicit-states.md §22, M15): a change whose debounce runs out after signing out, inside the
    // sync's grace, must not go up with an empty token nor show a failure (R1758000: that failure never shows).
    const api = fakeApi();
    const view = render(<Screen account={ready("p1")} api={api} />);
    await settleSyncs();
    await pass(1_000);
    writeAudioSettings({ master: 0.2 });
    view.rerender(<Screen account={{ kind: "anonymous" } as unknown as Account} api={api} />);
    await pass(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.save).not.toHaveBeenCalled();
    expect(readSettingsSyncState().phase).not.toBe("error");
    expect(readAudioSettings().master).toBe(0.2);
    view.unmount();
  });

  it("#1969 a release that comes due once the page is gone reaches for nothing, as when a test file's jsdom goes first", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1")} api={api} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(readSettingsSyncState().phase).toBe("saved");
    view.unmount();

    // A test file's teardown takes `window` away before the grace runs out; the release must not throw.
    vi.stubGlobal("window", undefined);
    try {
      await vi.advanceTimersByTimeAsync(SETTINGS_SYNC_GRACE_MS + 1);
    } finally {
      vi.unstubAllGlobals();
    }
    expect(vi.getTimerCount(), "the release came due").toBe(0);
    expect(readSettingsSyncState().phase, "and stopped nothing on a page that is gone").toBe("saved");
  });

  it("R634 another profile on the same screen restarts the sync: the old one stops, and the new one loads", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("saved");

    const heard = heardPhases();
    view.rerender(<Screen account={ready("p2", "active", "second")} api={api} />);
    await tick(0);
    expect(api.load.mock.calls.map(([token]) => token as string)).toEqual(["first", "second"]);
    expect(heard).toEqual(["signedOut", "syncing", "saved"]);

    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    expect(api.save).toHaveBeenCalledTimes(1);
    view.unmount();
  });

  it("R634 a screen that takes over within the grace brings its own token", async () => {
    const api = fakeApi();
    const one = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    await tick(0);
    one.unmount();
    const two = render(<Screen account={ready("p1", "active", "second")} api={api} />);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);

    expect(api.load.mock.calls.map(([token]) => token as string)).toEqual(["first"]);
    expect(api.save.mock.calls.map(([token]) => token as string)).toEqual(["second"]);
    two.unmount();
  });

  it("R634 each leave starts the grace afresh", async () => {
    const api = fakeApi();
    const one = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    one.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS / 2);
    const two = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    two.unmount();

    // Past the first leave's grace, inside the second's.
    await tick(SETTINGS_SYNC_GRACE_MS / 2 + 1);
    expect(readSettingsSyncState().phase).toBe("saved");
    await tick(SETTINGS_SYNC_GRACE_MS / 2);
    expect(readSettingsSyncState().phase).toBe("signedOut");
    expect(api.load).toHaveBeenCalledTimes(1);
  });

  it("R634 the sync holds while any screen does", async () => {
    const api = fakeApi();
    const one = render(<Screen account={ready("p1")} api={api} />);
    const two = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    one.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS * 2);
    expect(readSettingsSyncState().phase).toBe("saved");

    two.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS + 1);
    expect(readSettingsSyncState().phase).toBe("signedOut");
    expect(api.load).toHaveBeenCalledTimes(1);
  });

  it("R634 a screen that leaves while another holds the sync starts no grace, so the last leave's grace is whole", async () => {
    const api = fakeApi();
    const one = render(<Screen account={ready("p1")} api={api} />);
    const two = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    one.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS / 2);
    two.unmount();

    // Past a grace counted from the first leave, inside the last one's.
    await tick(SETTINGS_SYNC_GRACE_MS / 2 + 1);
    expect(readSettingsSyncState().phase).toBe("saved");
    await tick(SETTINGS_SYNC_GRACE_MS / 2);
    expect(readSettingsSyncState().phase).toBe("signedOut");
    expect(api.load).toHaveBeenCalledTimes(1);
  });

  it("R634 a screen whose profile another has replaced leaves no grace behind when it goes", async () => {
    const api = fakeApi();
    const old = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    await tick(0);
    const current = render(<Screen account={ready("p2", "active", "second")} api={api} />);
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("saved");
    expect(vi.getTimerCount(), "the new profile's sync, settled, holds no timer").toBe(0);

    old.unmount();

    expect(vi.getTimerCount(), "the replaced sync's last leave starts no grace").toBe(0);
    current.unmount();
  });

  it("R634 a grace that runs out after another profile took over stops nothing of the new one's", async () => {
    const api = fakeApi();
    const old = render(<Screen account={ready("p1", "active", "first")} api={api} />);
    await tick(0);
    old.unmount();
    // Within the old profile's grace, a screen for another one takes over.
    const current = render(<Screen account={ready("p2", "active", "second")} api={api} />);
    await tick(0);
    await tick(SETTINGS_SYNC_GRACE_MS + 1);
    expect(readSettingsSyncState().phase).toBe("saved");

    // Still the page's sync: a second screen of the new profile joins it rather than start another.
    const joined = render(<Screen account={ready("p2", "active", "second")} api={api} />);
    await tick(0);
    expect(api.load.mock.calls.map(([token]) => token as string)).toEqual(["first", "second"]);
    joined.unmount();
    current.unmount();
  });

  it("R634 the tests' reset leaves no grace pending and no listener subscribed", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    const heard = heardPhases();
    view.unmount();
    expect(vi.getTimerCount(), "the leave's grace").toBe(1);

    __resetSettingsSyncForTests();

    expect(vi.getTimerCount()).toBe(0);
    const again = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("saved");
    expect(heard, "a listener from before the reset hears nothing after it").toEqual([]);
    again.unmount();
  });

  it("R1758000 a load that fails once its sync has stopped shows no notice", async () => {
    const api = fakeApi();
    const release = gate(api);
    const view = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("syncing");
    view.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS + 1);
    expect(readSettingsSyncState().phase).toBe("signedOut");

    api.fail = true;
    release();
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("signedOut");
  });

  it("R1758000 a send that fails once its sync has stopped shows no notice", async () => {
    const api = fakeApi();
    const view = render(<Screen account={ready("p1")} api={api} />);
    await tick(0);

    const first = gate(api);
    await tick(1_000);
    writeAudioSettings({ master: 0.2 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    writeAudioSettings({ master: 0.3 });
    await tick(SETTINGS_SYNC_DEBOUNCE_MS);
    // The change made while the first was out goes next, and is held out in turn.
    const second = gate(api);
    first();
    await tick(0);
    expect(api.save).toHaveBeenCalledTimes(2);

    view.unmount();
    await tick(SETTINGS_SYNC_GRACE_MS + 1);
    expect(readSettingsSyncState().phase).toBe("signedOut");
    api.fail = true;
    second();
    await tick(0);
    expect(readSettingsSyncState().phase).toBe("signedOut");
  });
});

describe("#4015 prototype pollution", () => {
  it("a group smuggled in a hostile answer's prototype is never adopted", async () => {
    const api = fakeApi();
    // The outer entry carries a well-formed group shape, so only the key guard stops the fold.
    api.load.mockResolvedValueOnce(
      JSON.parse(
        `{"groups":{"__proto__":{"at":${T0 + 1_000},"values":{},"gameplay":{"at":${T0 + 1_000},"values":{"dragToPlay":false}}}}}`,
      ) as unknown as PlayerSettingsAccountCopy,
    );
    start(api);
    await settleSyncs();

    expect(readSettings().dragToPlay).toBe(true);
    expect(storedClock()).toEqual({});
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("a hostile stored clock keeps no proto keys", async () => {
    localStorage.setItem(SETTINGS_SYNC_STORAGE_KEY, `{"gameplay":${T0},"__proto__":${T0},"constructor":${T0}}`);
    const api = fakeApi();
    start(api);
    await settleSyncs();

    expect(storedClock()).toEqual({ gameplay: T0 });
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("R634 a __proto__ group in an answer never becomes the copy's prototype, which a group named after a group's own field would read through", async () => {
    const probe = probeGroup("values");
    const api = fakeApi();
    api.load.mockResolvedValueOnce(
      JSON.parse(`{"groups":{"__proto__":{"at":${T0 + 1_000},"values":{"x":1}}}}`) as unknown as PlayerSettingsAccountCopy,
    );
    started.push(startSettingsAccountSync({ token: () => "token", api, groups: [probe.group], now }));
    await settleSyncs();

    expect(probe.applied).toEqual([]);
    expect(readSettingsSyncState().phase).toBe("saved");
  });
});

describe("requestQueue", () => {
  it("runs requests in order, a failure skipped, and settles after the last", async () => {
    const { enqueue, settled } = requestQueue();
    const seen: string[] = [];
    enqueue(async () => {
      // Slower than the last: run side by side, "c" would land first.
      await Promise.resolve();
      await Promise.resolve();
      seen.push("a");
    });
    enqueue(() => Promise.reject(new Error("refused")));
    enqueue(async () => {
      seen.push("c");
    });
    await settled();
    expect(seen).toEqual(["a", "c"]);
  });
});
