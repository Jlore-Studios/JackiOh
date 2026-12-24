// R1834000: a signed-in account's per-card picks (R1655000) live on the account, and the device's store
// (`cards/cosmetics.ts`) is their cache. The device's own picks are sent up once, by the first active
// profile to sign in on it while it holds some (`POST /api/card-picks/upload` never overwrites a card
// the account holds); any other time the account's copy is read. Either answer replaces the device's
// copy, but for a write made here meanwhile, and lists the profile under CARD_PICKS_UPLOADED_KEY: an
// account's copy is never sent up again, so a pick cleared on another device never comes back from this
// one's cache. A failed request throws nothing into React; a failed load or upload changes nothing here
// and lists no profile, so the next sign-in tries again.
//
// R8985000: a pick made while a sync listens is owed, per profile and in page memory, until the server
// takes it. It is sent again when the tab wakes and when a sync starts, and lies over every account copy
// meanwhile. A pick the server refuses (400) is dropped and the account's copy read again.

import { pageWake } from "../game/net.ts";
import {
  ApiRequestError,
  getCardPicks,
  putCardPick,
  uploadCardPicks,
  type CardPicksEntry,
  type CardPicksResponse,
  type CardPickPut,
} from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { requestQueue, SETTINGS_SYNC_GRACE_MS, useAccountSync } from "../settings/accountSync.ts";
import { isRecord, isSafeKey } from "../wire/json.ts";
import {
  readAllCardPicks,
  replaceAllCardPicks,
  subscribeCardPickWrites,
  type CardPickChange,
  type StoredCardPicks,
} from "./cosmetics.ts";
import { readStoredJson, setStored } from "../net/storage.ts";

/** R1834000: the profiles whose account copy has replaced this device's picks, a JSON list of profile ids. */
export const CARD_PICKS_UPLOADED_KEY = "jackioh.cosmetics.cards.uploaded.v1";

/** The three requests, injectable so the tests never touch the network. */
export type CardPicksAccountApi = {
  load(token: string): Promise<CardPicksResponse>;
  upload(token: string, cards: CardPicksEntry[]): Promise<CardPicksResponse>;
  put(token: string, change: CardPickPut): Promise<CardPicksResponse>;
};

export const cardPicksAccountApi: CardPicksAccountApi = {
  load: getCardPicks,
  upload: uploadCardPicks,
  put: putCardPick,
};

export type CardPicksAccountSync = {
  /** Stop listening; an answer still in flight is ignored. */
  stop(): void;
  /** Resolves once no request is in flight (tests; nothing in the app waits on it). */
  settled(): Promise<void>;
};

/** The profiles listed under CARD_PICKS_UPLOADED_KEY; none where storage is missing, blocked or unparsable. */
function uploadedProfiles(): string[] {
  return readStoredJson(
    CARD_PICKS_UPLOADED_KEY,
    (parsed) => {
      // The helper types an array as a record; the list is the value as stored.
      const raw: unknown = parsed;
      return Array.isArray(raw) ? raw.filter((id): id is string => typeof id === "string") : [];
    },
    () => [],
  );
}

function markUploaded(profileId: string): void {
  // Storage that refuses it: the next sign-in may send the picks again, which overwrites nothing on the account.
  setStored(CARD_PICKS_UPLOADED_KEY, JSON.stringify([...uploadedProfiles(), profileId]));
}

/** The account's answer as the store's input, card id to picks; an answer of another shape is a failed request. */
function accountCopy(answer: unknown): Record<string, unknown> {
  if (!isRecord(answer) || !Array.isArray(answer.cards)) throw new Error("not a card picks answer");
  const picks: Record<string, unknown> = {};
  for (const entry of answer.cards as unknown[]) {
    // Issue #4015: a card id from outside never becomes an object key.
    if (isRecord(entry) && typeof entry.cardId === "string" && isSafeKey(entry.cardId)) picks[entry.cardId] = entry;
  }
  return picks;
}

/** Applies `change` to `picks[defId]` in place: a null field is dropped. */
function withChange(picks: Record<string, unknown>, defId: string, change: CardPickChange): void {
  const held = picks[defId];
  const next: Record<string, unknown> = isRecord(held) ? { ...held } : {};
  for (const [field, value] of Object.entries(change)) {
    if (value === null) delete next[field];
    else next[field] = value;
  }
  picks[defId] = next;
}

type Field = keyof CardPickChange;

/** A card's owed fields, each held as the write that last set it: its identity tells a send whether a newer pick replaced it. */
type OwedCard = Map<Field, CardPickChange>;

/** R8985000: the picks the account has not taken, by profile and card. Never stored: a reload forgets them. */
const owedPicks = new Map<string, Map<string, OwedCard>>();

function writesOf(write: CardPickChange): [Field, CardPickChange][] {
  return (Object.keys(write) as Field[]).map((field) => [field, write]);
}

/** The writes' fields as one change; a null stays, since it clears the pick. */
function changeOf(writes: Iterable<[Field, CardPickChange]>): CardPickChange {
  return Object.fromEntries(Array.from(writes, ([field, write]) => [field, write[field]]));
}

function owe(profileId: string, defId: string, write: CardPickChange): void {
  const cards = owedPicks.get(profileId) ?? new Map<string, OwedCard>();
  owedPicks.set(profileId, cards);
  cards.set(defId, new Map([...(cards.get(defId) ?? []), ...writesOf(write)]));
}

/** The server has answered for `sent`: each field stops being owed unless a newer pick has replaced it. */
function settle(profileId: string, defId: string, sent: [Field, CardPickChange][]): void {
  const cards = owedPicks.get(profileId);
  const card = cards?.get(defId);
  if (card === undefined) return;
  for (const [field, write] of sent) if (card.get(field) === write) card.delete(field);
  if (card.size === 0) cards?.delete(defId);
}

/** R1834000: keeps `profileId`'s per-card picks level between this device and the account of `token()`. */
export function startCardPicksAccountSync(options: {
  profileId: string;
  token: () => string;
  api: CardPicksAccountApi;
}): CardPicksAccountSync {
  const { profileId, token, api } = options;
  let stopped = false;
  /** Whether the first load has ended; until it has, a pick waits for it. */
  let loaded = false;
  /** The writes whose own request has yet to run, which a resend leaves to it, lest an older one land after. */
  const queued = new Set<CardPickChange>();
  /** One resend at most waits its turn, however many wakes arrive together. */
  let resending = false;
  /** One request after those before it; a failure is swallowed, so the next still runs. */
  const { enqueue, settled } = requestQueue();

  /** Puts the account's copy in place of the device's, the picks still owed laid over it. */
  const adopt = (copy: Record<string, unknown>): void => {
    for (const [defId, card] of owedPicks.get(profileId) ?? []) withChange(copy, defId, changeOf(card));
    replaceAllCardPicks(copy);
  };

  /** After a refusal: the account's copy, read again. */
  const reload = async (): Promise<void> => {
    if (stopped || token() === "") return;
    const copy = accountCopy(await api.load(token()));
    if (!stopped) adopt(copy);
  };

  /** One `PUT` of `defId`'s `writes`; false when they stay owed. */
  const put = async (defId: string, writes: [Field, CardPickChange][]): Promise<boolean> => {
    // A stopped sync sends nothing more, and a signed-out screen's token is empty (R634).
    if (stopped || token() === "") return false;
    try {
      accountCopy(await api.put(token(), { cardId: defId, ...changeOf(writes) }));
    } catch (cause) {
      if (!(cause instanceof ApiRequestError) || cause.status !== 400) return false;
      settle(profileId, defId, writes);
      await reload();
      return true;
    }
    settle(profileId, defId, writes);
    return true;
  };

  const send = (defId: string, write: CardPickChange): void => {
    queued.add(write);
    enqueue(async () => {
      queued.delete(write);
      await put(defId, writesOf(write));
    });
  };

  /** Sends what is owed, one `PUT` a card, stopping at the first that stays owed: the rest would fail alike. */
  const resend = (): void => {
    if (resending) return;
    resending = true;
    enqueue(async () => {
      resending = false;
      for (const [defId, card] of owedPicks.get(profileId) ?? []) {
        const writes = [...card].filter(([, write]) => !queued.has(write));
        if (writes.length > 0 && !(await put(defId, writes))) return;
      }
    });
  };

  const unsubscribe = subscribeCardPickWrites((defId, change) => {
    if (stopped) return;
    owe(profileId, defId, change);
    if (loaded) send(defId, change);
  });
  const unwake = pageWake(resend);

  enqueue(async () => {
    try {
      const device = readAllCardPicks();
      // Once any profile's copy has replaced the store, what it holds is an account's, not the device's own.
      const upload = Object.keys(device).length > 0 && uploadedProfiles().length === 0;
      let copy: Record<string, unknown>;
      if (upload) {
        const cards = Object.entries(device).map(([cardId, picks]: [string, StoredCardPicks]): CardPicksEntry => ({ cardId, ...picks }));
        copy = accountCopy(await api.upload(token(), cards));
      } else {
        copy = accountCopy(await api.load(token()));
      }
      if (!uploadedProfiles().includes(profileId)) markUploaded(profileId);
      if (!stopped) adopt(copy);
    } finally {
      loaded = true;
      resend();
    }
  });

  return {
    stop: () => {
      stopped = true;
      unsubscribe();
      unwake();
    },
    settled,
  };
}

// Shared page sync, as `settings/accountSync.ts` shares its own: every gated screen mounts the hook.

type Shared = { profileId: string; sync: CardPicksAccountSync; users: number; setToken: (token: () => string) => void; stopTimer: ReturnType<typeof setTimeout> | null };

let shared: Shared | null = null;

function attach(profileId: string, token: () => string, api: () => CardPicksAccountApi): () => void {
  if (shared !== null && shared.profileId !== profileId) {
    if (shared.stopTimer !== null) clearTimeout(shared.stopTimer);
    shared.sync.stop();
    shared = null;
  }
  if (shared === null) {
    let readToken = token;
    const sync = startCardPicksAccountSync({
      profileId,
      token: () => readToken(),
      api: {
        load: (bearer) => api().load(bearer),
        upload: (bearer, cards) => api().upload(bearer, cards),
        put: (bearer, change) => api().put(bearer, change),
      },
    });
    shared = {
      profileId,
      sync,
      users: 0,
      setToken: (next) => {
        readToken = next;
      },
      stopTimer: null,
    };
  }
  const mine = shared;
  if (mine.stopTimer !== null) clearTimeout(mine.stopTimer);
  mine.stopTimer = null;
  mine.users += 1;
  mine.setToken(token);
  return () => {
    mine.users -= 1;
    if (mine.users > 0 || shared !== mine) return;
    mine.stopTimer = setTimeout(() => {
      // A page gone by then has no listener left to remove (#1969, as `settings/accountSync.ts`).
      if (typeof window === "undefined" || shared !== mine || mine.users > 0) return;
      mine.sync.stop();
      shared = null;
    }, SETTINGS_SYNC_GRACE_MS);
  };
}

/** R1834000: an active account's per-card picks are kept level with this device's, on every gated screen. */
export function useCardPicksAccountSync(account: Account, api: CardPicksAccountApi = cardPicksAccountApi): void {
  useAccountSync(account, api, attach);
}

/** Test seam: a new page, with no sync running. */
export function resetCardPicksSyncForTests(): void {
  if (shared?.stopTimer !== null && shared?.stopTimer !== undefined) clearTimeout(shared.stopTimer);
  shared?.sync.stop();
  shared = null;
  owedPicks.clear();
}
