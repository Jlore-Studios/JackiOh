// Account/device settings sync (SPEC §9.1, §9.4; R321, R633, R634, R8892000).
// A per-group timestamp chooses the newer side without delaying the game; one request at a time,
// and a failed request leaves device settings intact for a later retry. Every change made here is timed,
// whether or not a sync is running. Every save goes with `keepalive`, to get through as the page closes
// (R9031000).

import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from "react";

import {
  getPlayerSettings,
  putPlayerSettings,
  type PlayerSettingsAccountCopy,
  type PlayerSettingsGroup,
  type SendOptions,
} from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { isCount, isRecord, isSafeKey } from "../wire/json.ts";
import { SETTINGS_GROUPS, type SettingsGroup } from "./groups.ts";
import { readStoredJson, setStored } from "../net/storage.ts";

/** Per group, when this device last changed it (epoch ms). Not a setting. */
export const SETTINGS_SYNC_STORAGE_KEY = "jackioh.settings.sync.v1";
/** So a dragged slider is one request. */
export const SETTINGS_SYNC_DEBOUNCE_MS = 600;
/** So moving between screens does not restart the sync. */
export const SETTINGS_SYNC_GRACE_MS = 1500;

/** A failure is swallowed, so the next request still runs. `settled` waits for all. */
export type RequestQueue = { enqueue: (request: () => Promise<unknown>) => void; settled: () => Promise<void> };

export function requestQueue(): RequestQueue {
  let queue: Promise<void> = Promise.resolve();
  let pending = 0;
  return {
    enqueue: (request) => {
      pending += 1;
      queue = queue
        .then(request)
        .then(
          () => undefined,
          () => undefined,
        )
        .finally(() => {
          pending -= 1;
        });
    },
    settled: async () => {
      while (pending > 0) await queue;
    },
  };
}

export type SettingsAccountApi = {
  load(token: string): Promise<PlayerSettingsAccountCopy>;
  save(token: string, groups: Record<string, PlayerSettingsGroup>, options?: SendOptions): Promise<PlayerSettingsAccountCopy>;
};

export const settingsAccountApi: SettingsAccountApi = {
  load: getPlayerSettings,
  save: putPlayerSettings,
};


export type SettingsSyncPhase = "signedOut" | "syncing" | "saved" | "error";

export type SettingsSyncState = {
  phase: SettingsSyncPhase;
};

let state: SettingsSyncState = { phase: "signedOut" };
const stateListeners = new Set<() => void>();
let activeSync: SettingsAccountSync | null = null;

function setState(phase: SettingsSyncPhase): void {
  if (phase === state.phase) return;
  state = { phase };
  for (const listener of [...stateListeners]) listener();
}

export function readSettingsSyncState(): SettingsSyncState {
  return state;
}

export function subscribeSettingsSyncState(listener: () => void): () => void {
  stateListeners.add(listener);
  return () => {
    stateListeners.delete(listener);
  };
}

export function useSettingsSyncState(): SettingsSyncState {
  return useSyncExternalStore(subscribeSettingsSyncState, readSettingsSyncState, readSettingsSyncState);
}

export function retrySettingsSync(): void {
  activeSync?.retry();
}


function readClock(): Record<string, number> {
  return readStoredJson(
    SETTINGS_SYNC_STORAGE_KEY,
    (raw) => {
      const clock: Record<string, number> = {};
      if (!isRecord(raw)) return clock;
      for (const [id, at] of Object.entries(raw)) {
        // Issue #4015: a stored key from outside never becomes an object key.
        if (!isSafeKey(id)) continue;
        if (isCount(at) && at > 0) clock[id] = at;
      }
      return clock;
    },
    () => ({}),
  );
}

/** The page's clock, shared by every sync and the recorder, and mirrored to storage. */
let clock: Record<string, number> = {};

/** Takes storage's later times (another tab's) into the page's clock, but for the groups just `lowered`. */
function mergeStoredClock(lowered?: ReadonlySet<string>): void {
  for (const [id, at] of Object.entries(readClock())) {
    if (!lowered?.has(id)) clock[id] = Math.max(at, clock[id] ?? 0);
  }
}

function persist(lowered?: ReadonlySet<string>): void {
  mergeStoredClock(lowered);
  // Unavailable storage leaves the in-memory clock.
  setStored(SETTINGS_SYNC_STORAGE_KEY, JSON.stringify(clock));
}

/** True while an account value is applied to its store. */
let adopting = false;

/**
 * R8892000: whether a store's notification is a change made here: not the account's copy being applied, nor
 * another tab's write, which every store passes on from inside its `storage` listener.
 */
function isChangeHere(): boolean {
  return !adopting && window.event?.type !== "storage";
}

/** The time a change takes: now, or just after any time already held for the group. */
function stamp(id: string, now: number): void {
  mergeStoredClock();
  clock[id] = Math.max(now, (clock[id] ?? 0) + 1);
  persist();
}

/** Syncs listening now. Each times the changes it hears, so the recorder leaves those to it. */
let listeningSyncs = 0;

/**
 * R8892000: times each change made while no sync runs (signed out, or on a screen that holds none), so the next
 * sync sends it. Held for the page's life (`App`); returns what stops it.
 */
export function recordSettingsChanges(now: () => number = Date.now): () => void {
  const unsubscribes = SETTINGS_GROUPS.map((group) =>
    group.subscribe(() => {
      if (listeningSyncs === 0 && isChangeHere()) stamp(group.id, now());
    }),
  );
  return () => {
    for (const unsubscribe of unsubscribes) unsubscribe();
  };
}

function sameValues(a: Record<string, unknown>, b: Record<string, unknown>): boolean {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}

/** The server's answer, read as untrusted input. */
function accountCopy(raw: unknown): PlayerSettingsAccountCopy {
  // Stryker disable next-line OptionalChaining: a null answer throws a TypeError here instead of the Error below, and both callers catch either alike
  const groups = (raw as { groups?: unknown } | null)?.groups;
  if (!isRecord(groups)) {
    // Stryker disable next-line StringLiteral: nothing reads the message: R634 raises nothing, and run's catch only says "error"
    throw new Error("not a settings answer");
  }
  const copy: PlayerSettingsAccountCopy = { groups: {} };
  for (const [id, group] of Object.entries(groups)) {
    // Issue #4015: a group id from outside never becomes an object key.
    if (!isSafeKey(id)) continue;
    const held = group as { at?: unknown; values?: unknown } | null;
    if (typeof held?.at !== "number" || typeof held.values !== "object" || held.values === null) continue;
    copy.groups[id] = { at: held.at, values: held.values as PlayerSettingsGroup["values"] };
  }
  return copy;
}


export type SettingsAccountSync = {
  /** Stop listening; an answer still in flight is ignored. */
  stop(): void;
  /** Resolves once no request is in flight (tests only). */
  settled(): Promise<void>;
  /** Loads again if the first load never answered, else sends what is owed. */
  retry(): void;
};

export type SettingsAccountSyncOptions = {
  /** Read at each request, so a renewed token is the one used. */
  token: () => string;
  api: SettingsAccountApi;
  groups?: readonly SettingsGroup[];
  now?: () => number;
  debounceMs?: number;
};

export function startSettingsAccountSync(options: SettingsAccountSyncOptions): SettingsAccountSync {
  const groups = options.groups ?? SETTINGS_GROUPS;
  const now = options.now ?? Date.now;
  const debounceMs = options.debounceMs ?? SETTINGS_SYNC_DEBOUNCE_MS;
  mergeStoredClock();

  let stopped = false;
  let loaded = false;
  const owed = new Set<string>();
  let timer: ReturnType<typeof setTimeout> | null = null;
  let running: Promise<void> | null = null;
  let again = false;

  const adopt = (group: SettingsGroup, held: PlayerSettingsGroup): void => {
    adopting = true;
    try {
      group.apply(held.values);
    } finally {
      adopting = false;
    }
    clock[group.id] = held.at;
    owed.delete(group.id);
    persist();
  };

  const reconcile = (copy: PlayerSettingsAccountCopy): void => {
    for (const group of groups) {
      const held = copy.groups[group.id];
      const at = clock[group.id] ?? 0;
      if (held !== undefined && (held.at > at || at === 0)) adopt(group, held);
      else if (at > 0 && (held === undefined || at > held.at)) owed.add(group.id);
    }
  };

  const send = async (): Promise<void> => {
    if (owed.size === 0) {
      setState("saved");
      return;
    }
    const sent: Record<string, PlayerSettingsGroup> = {};
    for (const group of groups) {
      if (owed.has(group.id)) sent[group.id] = { at: clock[group.id] ?? 0, values: group.read() };
    }
    owed.clear();
    setState("syncing");
    let answer: PlayerSettingsAccountCopy;
    try {
      // R9031000: always `keepalive`, since a save cannot know that its page is about to close.
      answer = accountCopy(await options.api.save(options.token(), sent, { keepalive: true }));
    } catch (cause) {
      for (const id of Object.keys(sent)) owed.add(id);
      throw cause;
    }
    if (stopped) return;
    // Use the server's lower timestamp for unchanged values, or a fast device resends forever. A group
    // changed again while the request was out keeps its own time, or its next send would tie the
    // server's and be refused (R634: "with this device's values").
    const lowered = new Set<string>();
    for (const [id, mine] of Object.entries(sent)) {
      const held = answer.groups[id];
      if (held !== undefined && held.at < mine.at && clock[id] === mine.at && sameValues(held.values, mine.values)) {
        clock[id] = held.at;
        lowered.add(id);
      }
    }
    // Another tab's higher time wins unless this sync has just lowered it.
    persist(lowered);
    reconcile(answer);
    setState("saved");
  };

  const load = async (): Promise<void> => {
    setState("syncing");
    const copy = accountCopy(await options.api.load(options.token()));
    if (stopped) return;
    // Another tab may have timed a change since this sync started.
    mergeStoredClock();
    reconcile(copy);
    loaded = true;
    await send();
  };

  /** Sends again for changes that arrive during a request; never rejects. */
  const run = (first: () => Promise<void>): void => {
    // R634, R1758000: signed out (a screen's token gone, inside the grace), nothing is sent and nothing fails.
    if (options.token() === "") return;
    running = (async () => {
      try {
        await first();
      } catch {
        // R634: offline, a server error or an answer that is not one. The device keeps what it has.
        if (!stopped) setState("error");
        return;
      }
      while (again && !stopped && options.token() !== "") {
        again = false;
        try {
          await send();
        } catch {
          if (!stopped) setState("error");
          return;
        }
      }
    })().finally(() => {
      running = null;
    });
  };

  /** Called only by the debounce and `flushNow`, which `stop` clears and unhooks. */
  const kick = (): void => {
    if (running !== null) {
      again = true;
      return;
    }
    run(loaded ? send : load);
  };

  const clearTimer = (): void => {
    clearTimeout(timer ?? undefined);
    timer = null;
  };

  const onChange = (id: string): void => {
    if (stopped || !isChangeHere()) return;
    stamp(id, now());
    owed.add(id);
    // `reconcile` preserves changes made before the first load returns; once it has failed, this change
    // loads again (R634: the next change sends what is owed).
    if (!loaded && running !== null) return;
    clearTimer();
    timer = setTimeout(() => {
      timer = null;
      kick();
    }, debounceMs);
  };

  const unsubscribes = groups.map((group) =>
    group.subscribe(() => {
      onChange(group.id);
    }),
  );
  listeningSyncs += 1;

  const flushNow = (): void => {
    if (owed.size === 0 || !loaded) return;
    clearTimer();
    kick();
  };
  const retry = (): void => {
    if (stopped) return;
    clearTimer();
    if (running !== null) {
      again = true;
      return;
    }
    run(loaded ? send : load);
  };
  const onVisibility = (): void => {
    if (document.visibilityState === "hidden") flushNow();
    else if (state.phase === "error") retry();
  };
  const onOnline = (): void => {
    if (state.phase === "error") retry();
  };
  document.addEventListener("visibilitychange", onVisibility);
  window.addEventListener("pagehide", flushNow);
  window.addEventListener("online", onOnline);

  run(load);

  return {
    stop: () => {
      if (stopped) return;
      stopped = true;
      listeningSyncs -= 1;
      clearTimer();
      for (const unsubscribe of unsubscribes) unsubscribe();
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("pagehide", flushNow);
      window.removeEventListener("online", onOnline);
    },
    settled: async () => {
      while (running !== null) await running;
    },
    retry,
  };
}


/** One screen's place in the page's sync: how to read its token and api. */
type Holder = { token: () => string; api: () => SettingsAccountApi };

/**
 * R8892000: the screens holding a sync, in the order they joined. Each request reads the last to join that is
 * still mounted (one that has left holds a token nothing renews or clears), or, through the grace, the last to leave.
 */
type Places = { holders: Holder[]; left: Holder };

function reader(places: Places): Holder {
  return places.holders.at(-1) ?? places.left;
}

type Shared = {
  profileId: string;
  sync: SettingsAccountSync;
  places: Places;
  stopTimer: ReturnType<typeof setTimeout> | null;
};

let shared: Shared | null = null;

function attach(profileId: string, token: () => string, api: () => SettingsAccountApi): () => void {
  if (shared !== null && shared.profileId !== profileId) {
    shared.sync.stop();
    shared = null;
    activeSync = null;
    setState("signedOut");
  }
  const holder: Holder = { token, api };
  if (shared === null) {
    const places: Places = { holders: [holder], left: holder };
    const sync = startSettingsAccountSync({
      token: () => reader(places).token(),
      api: {
        load: (bearer) => reader(places).api().load(bearer),
        save: (bearer, groups, sendOptions) => reader(places).api().save(bearer, groups, sendOptions),
      },
    });
    shared = { profileId, sync, places, stopTimer: null };
    activeSync = sync;
  } else {
    shared.places.holders.push(holder);
  }
  const mine = shared;
  clearTimeout(mine.stopTimer ?? undefined);
  mine.stopTimer = null;
  return () => {
    const { holders } = mine.places;
    holders.splice(holders.indexOf(holder), 1);
    mine.places.left = holder;
    if (holders.length > 0 || shared !== mine) return;
    mine.stopTimer = setTimeout(() => {
      // A page gone by then has no listener left to remove; only a test file's jsdom can go first (#1969).
      // No screen holds `mine` here: `attach` clears this timer whenever one joins it.
      if (typeof window === "undefined" || shared !== mine) return;
      mine.sync.stop();
      shared = null;
      activeSync = null;
      setState("signedOut");
    }, SETTINGS_SYNC_GRACE_MS);
  };
}

/**
 * R634: while `account` is an active one, this screen holds a place in a page-wide sync, which `attach`
 * joins or starts for the profile. A renewed token and a new `api` reach it through the readers of a screen
 * that is still mounted; another profile restarts it.
 */
export function useAccountSync<Api>(
  account: Account,
  api: Api,
  attach: (profileId: string, token: () => string, api: () => Api) => () => void,
): void {
  const active = account.kind === "ready" && account.me.profile.status === "active";
  const profileId = active ? account.me.profile.id : null;
  const live = active ? account.token : "";
  const session = useRef({ profileId, token: live });
  const requests = useRef(api);
  useLayoutEffect(() => {
    session.current = { profileId, token: live };
    requests.current = api;
  }, [profileId, live, api]);

  useEffect(() => {
    if (profileId === null) return;
    return attach(
      profileId,
      // R8985000: a screen that has moved to another profile has no token for this one's sync, even before
      // that sync is stopped.
      () => (session.current.profileId === profileId ? session.current.token : ""),
      () => requests.current,
    );
  }, [profileId, attach]);
}

export function useSettingsAccountSync(account: Account, api: SettingsAccountApi = settingsAccountApi): void {
  useAccountSync(account, api, attach);
}

export function __resetSettingsSyncForTests(): void {
  clearTimeout(shared?.stopTimer ?? undefined);
  shared?.sync.stop();
  shared = null;
  activeSync = null;
  clock = {};
  state = { phase: "signedOut" };
  stateListeners.clear();
}
