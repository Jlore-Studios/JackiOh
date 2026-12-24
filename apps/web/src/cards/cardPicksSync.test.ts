// R1834000: each card's picks live on the account, and the device's store is their cache
// (`cards/cardPicksSync.ts`). The fake account keeps picks as the server does: the upload writes only
// the cards it holds no row for, a change patches one card, and every answer is all of them.

import { act, renderHook } from "@testing-library/react";
import { useLayoutEffect } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ApiRequestError, ApiUnreachableError, type CardPickPut, type CardPicksEntry, type CardPicksResponse } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { useAccountSync } from "../settings/accountSync.ts";
import {
  CARD_PICKS_UPLOADED_KEY,
  resetCardPicksSyncForTests,
  startCardPicksAccountSync,
  useCardPicksAccountSync,
  type CardPicksAccountApi,
  type CardPicksAccountSync,
} from "./cardPicksSync.ts";
import {
  cosmeticsOf,
  readAllCardPicks,
  resetCosmeticsForTests,
  writeCardFullArt,
  writeCardPick,
  type CosmeticId,
  type CosmeticKind,
} from "./cosmetics.ts";

/** The registry's `index`th entry of `kind` that is not its default. */
function item(kind: CosmeticKind, index: number): CosmeticId {
  const found = cosmeticsOf(kind).filter((cosmetic) => !cosmetic.default)[index];
  if (found === undefined) throw new Error(`no ${kind} item ${String(index)}`);
  return found.id;
}

const [FOIL, OTHER_FOIL] = [item("foil", 0), item("foil", 1)];
const [BORDER, OTHER_BORDER] = [item("border", 0), item("border", 1)];

type FakeAccount = CardPicksAccountApi & {
  stored: Map<string, CardPicksEntry>;
  calls: string[];
  uploads: CardPicksEntry[][];
  puts: CardPickPut[];
  /** Makes the named request fail at the network until set back to null. */
  failing: "load" | "upload" | "put" | null;
  /** What a failing `put` throws: the network's own error unless set. */
  putError: Error;
};

function fakeAccount(initial: CardPicksEntry[] = []): FakeAccount {
  const answer = () => ({ cards: [...account.stored.values()].sort((a, b) => a.cardId.localeCompare(b.cardId)).map((entry) => ({ ...entry })) });
  const account: FakeAccount = {
    stored: new Map(initial.map((entry) => [entry.cardId, { ...entry }])),
    calls: [],
    uploads: [],
    puts: [],
    failing: null,
    putError: new TypeError("Failed to fetch"),
    load: vi.fn(async (token: string) => {
      account.calls.push(`load ${token}`);
      if (account.failing === "load") throw new TypeError("Failed to fetch");
      return answer();
    }),
    upload: vi.fn(async (token: string, cards: CardPicksEntry[]) => {
      account.calls.push(`upload ${token}`);
      account.uploads.push(structuredClone(cards));
      if (account.failing === "upload") throw new TypeError("Failed to fetch");
      for (const entry of cards) if (!account.stored.has(entry.cardId)) account.stored.set(entry.cardId, { ...entry });
      return answer();
    }),
    put: vi.fn(async (token: string, change: CardPickPut) => {
      account.calls.push(`put ${token}`);
      account.puts.push({ ...change });
      if (account.failing === "put") throw account.putError;
      const next: Record<string, unknown> = { ...account.stored.get(change.cardId), cardId: change.cardId };
      for (const [field, value] of Object.entries(change)) {
        if (field === "cardId") continue;
        if (value === null) delete next[field];
        else next[field] = value;
      }
      account.stored.set(change.cardId, next as CardPicksEntry);
      return answer();
    }),
  };
  return account;
}

const running: CardPicksAccountSync[] = [];

function start(account: FakeAccount, profileId = "u1"): CardPicksAccountSync {
  const sync = startCardPicksAccountSync({ profileId, token: () => `tok-${profileId}`, api: account });
  running.push(sync);
  return sync;
}

function uploaded(): unknown {
  const raw = window.localStorage.getItem(CARD_PICKS_UPLOADED_KEY);
  return raw === null ? null : JSON.parse(raw);
}

beforeEach(() => {
  window.localStorage.clear();
  resetCosmeticsForTests();
  resetCardPicksSyncForTests();
});

afterEach(() => {
  for (const sync of running.splice(0)) sync.stop();
  resetCardPicksSyncForTests();
  resetCosmeticsForTests();
  window.localStorage.clear();
});

describe("R1834000 each card's picks live on the account", () => {
  it("R1834000 the first sign-in uploads once, then the server wins", async () => {
    expect(CARD_PICKS_UPLOADED_KEY).toBe("jackioh.cosmetics.cards.uploaded.v1");
    writeCardPick("core-004", "border", BORDER);
    writeCardFullArt("core-008", false);
    // The account already holds a pick for core-004, which the upload does not overwrite.
    const account = fakeAccount([{ cardId: "core-004", border: OTHER_BORDER }]);

    const first = start(account);
    await first.settled();
    expect(account.calls).toEqual(["upload tok-u1"]);
    expect(account.uploads).toEqual([
      [
        { cardId: "core-004", border: BORDER },
        { cardId: "core-008", fullArt: false },
      ],
    ]);
    expect(uploaded()).toEqual(["u1"]);
    expect(readAllCardPicks()).toEqual({ "core-004": { border: OTHER_BORDER }, "core-008": { fullArt: false } });
    first.stop();

    // The next sign-in reads the account's copy, which replaces the device's, and sends nothing back.
    account.stored.set("core-005", { cardId: "core-005", foil: FOIL });
    account.stored.delete("core-008");
    writeCardPick("core-006", "foil", OTHER_FOIL);
    const second = start(account);
    await second.settled();
    expect(account.calls).toEqual(["upload tok-u1", "load tok-u1"]);
    expect(readAllCardPicks()).toEqual({ "core-004": { border: OTHER_BORDER }, "core-005": { foil: FOIL } });
    expect(account.puts).toEqual([]);
    expect(uploaded()).toEqual(["u1"]);
  });

  it("R1834000 a device with no picks reads the account's and uploads nothing", async () => {
    const account = fakeAccount([{ cardId: "core-004", foil: FOIL, fullArt: true }]);
    await start(account).settled();
    expect(account.calls).toEqual(["load tok-u1"]);
    expect(readAllCardPicks()).toEqual({ "core-004": { foil: FOIL, fullArt: true } });
    expect(uploaded()).toEqual(["u1"]);
  });

  it("R1834000 a pick cleared on another device never comes back from this one's cache", async () => {
    const account = fakeAccount([{ cardId: "core-004", foil: FOIL }]);
    const first = start(account);
    await first.settled();
    expect(readAllCardPicks()).toEqual({ "core-004": { foil: FOIL } });
    first.stop();

    // Another device clears the pick; this one still holds it as the account's copy.
    account.stored.delete("core-004");
    await start(account).settled();
    expect(account.calls).toEqual(["load tok-u1", "load tok-u1"]);
    expect(account.uploads).toEqual([]);
    expect(account.stored.has("core-004")).toBe(false);
    expect(readAllCardPicks()).toEqual({});
  });

  it("R1834000 a second profile never sends the first's copy up as its own", async () => {
    writeCardPick("core-004", "border", BORDER);
    const one = fakeAccount();
    const first = start(one, "u1");
    await first.settled();
    expect(one.calls).toEqual(["upload tok-u1"]);
    first.stop();

    const two = fakeAccount([{ cardId: "core-005", foil: FOIL }]);
    await start(two, "u2").settled();
    expect(two.calls).toEqual(["load tok-u2"]);
    expect(two.stored.has("core-004")).toBe(false);
    expect(readAllCardPicks()).toEqual({ "core-005": { foil: FOIL } });
    expect(uploaded()).toEqual(["u1", "u2"]);
  });

  it("R1834000 a failed upload lists no profile and leaves the device's picks, and the next sign-in uploads them", async () => {
    writeCardPick("core-004", "border", BORDER);
    const account = fakeAccount();
    account.failing = "upload";

    const first = start(account);
    await expect(first.settled()).resolves.toBeUndefined();
    expect(uploaded()).toBeNull();
    expect(readAllCardPicks()).toEqual({ "core-004": { border: BORDER } });
    first.stop();

    account.failing = null;
    await start(account).settled();
    expect(account.calls).toEqual(["upload tok-u1", "upload tok-u1"]);
    expect(account.stored.get("core-004")).toEqual({ cardId: "core-004", border: BORDER });
    expect(uploaded()).toEqual(["u1"]);
  });

  it("#8252 an unreadable, malformed or non-array uploaded list lists no profile", async () => {
    for (const raw of ["{not json", "5", '"u1"', "null", "{}", JSON.stringify({ 0: "u1" }), JSON.stringify([7, null])]) {
      window.localStorage.setItem(CARD_PICKS_UPLOADED_KEY, raw);
      writeCardPick("core-004", "border", BORDER);
      const account = fakeAccount();
      await start(account).settled();
      expect(account.calls, raw).toEqual(["upload tok-u1"]);
      expect(uploaded(), raw).toEqual(["u1"]);
      for (const sync of running.splice(0)) sync.stop();
      resetCardPicksSyncForTests();
    }

    // Ids that are no string are dropped, the rest stand: u1 is listed, so its picks load and none upload.
    window.localStorage.setItem(CARD_PICKS_UPLOADED_KEY, JSON.stringify([7, null, "u1"]));
    const listed = fakeAccount();
    await start(listed).settled();
    expect(listed.calls).toEqual(["load tok-u1"]);
    for (const sync of running.splice(0)) sync.stop();
    resetCardPicksSyncForTests();

    // A list storage cannot read lists none, so the picks upload again.
    window.localStorage.setItem(CARD_PICKS_UPLOADED_KEY, JSON.stringify(["u1"]));
    writeCardPick("core-004", "border", BORDER);
    const getItem = Storage.prototype.getItem;
    const unreadable = vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key: string) {
      if (key === CARD_PICKS_UPLOADED_KEY) throw new Error("blocked");
      return getItem.call(this, key);
    });
    const blocked = fakeAccount();
    await start(blocked).settled();
    unreadable.mockRestore();
    expect(blocked.calls).toEqual(["upload tok-u1"]);
  });

  it("R1834000 an equip is sent", async () => {
    const account = fakeAccount();
    const sync = start(account);
    await sync.settled();

    writeCardPick("core-004", "foil", FOIL);
    writeCardFullArt("core-008", true);
    writeCardPick("core-004", "foil", null);
    await sync.settled();
    expect(account.puts).toEqual([
      { cardId: "core-004", foil: FOIL },
      { cardId: "core-008", fullArt: true },
      { cardId: "core-004", foil: null },
    ]);
    expect([...account.stored.values()]).toEqual([{ cardId: "core-004" }, { cardId: "core-008", fullArt: true }]);

    // A failed send throws nothing and leaves the pick worn here; the next one is still sent.
    account.failing = "put";
    writeCardPick("core-005", "border", BORDER);
    await sync.settled();
    account.failing = null;
    writeCardPick("core-006", "border", OTHER_BORDER);
    await sync.settled();
    expect(account.puts.slice(-2)).toEqual([
      { cardId: "core-005", border: BORDER },
      { cardId: "core-006", border: OTHER_BORDER },
    ]);
    expect(readAllCardPicks()).toMatchObject({ "core-005": { border: BORDER }, "core-006": { border: OTHER_BORDER } });

    // Once stopped, a write is the device's alone.
    sync.stop();
    writeCardPick("core-007", "foil", FOIL);
    await sync.settled();
    expect(account.puts).toHaveLength(5);
  });

  it("R1834000 an equip made while the account's copy is on its way stands, and is sent after it", async () => {
    const account = fakeAccount([{ cardId: "core-005", foil: FOIL }]);
    let answer: () => void = () => undefined;
    const load = account.load;
    account.load = vi.fn(
      (token: string) =>
        new Promise<CardPicksResponse>((resolve) => {
          answer = () => {
            resolve(load(token));
          };
        }),
    );
    const sync = start(account);
    await Promise.resolve();

    writeCardPick("core-004", "border", BORDER);
    expect(account.puts).toEqual([]);
    answer();
    await sync.settled();
    expect(readAllCardPicks()).toEqual({ "core-004": { border: BORDER }, "core-005": { foil: FOIL } });
    expect(account.puts).toEqual([{ cardId: "core-004", border: BORDER }]);
  });

  it("R1834000 only an active account syncs, once for every screen that mounts the hook", async () => {
    const account = fakeAccount();
    const ready = (status: "active" | "pending"): Account => ({
      kind: "ready",
      token: "tok-u1",
      me: { profile: { id: "u1", status }, needsInviteCode: status === "pending", emailVerified: true, currentMatchId: null, email: "u1@example.com" },
    });

    const pending = renderHook(() => useCardPicksAccountSync(ready("pending"), account));
    await act(async () => {
      await Promise.resolve();
    });
    expect(account.calls).toEqual([]);
    pending.unmount();

    const screenA = renderHook(() => useCardPicksAccountSync(ready("active"), account));
    const screenB = renderHook(() => useCardPicksAccountSync(ready("active"), account));
    await act(async () => {
      await Promise.resolve();
    });
    expect(account.calls).toEqual(["load tok-u1"]);
    screenA.unmount();
    screenB.unmount();
  });

  it("a hostile account answer replaces nothing polluted (#4015)", async () => {
    const account = fakeAccount();
    account.load = vi.fn(async () =>
      JSON.parse(
        `{"cards":[{"cardId":"__proto__","foil":"${FOIL}"},{"cardId":"constructor","foil":"${FOIL}"},{"cardId":"core-004","foil":"${FOIL}"}]}`,
      ),
    );
    await start(account).settled();
    expect(readAllCardPicks()).toEqual({ "core-004": { foil: FOIL } });
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });
});

const unreachable = (): ApiUnreachableError => new ApiUnreachableError(new TypeError("Failed to fetch"));

const answered = (status: number): ApiRequestError => new ApiRequestError(status, { code: "bad_request", message: "no" });

/** An account whose `PUT`s fail as `error`, unreachable unless said, until `failing` is cleared. */
function offlineAccount(error: Error = unreachable(), initial: CardPicksEntry[] = []): FakeAccount {
  const account = fakeAccount(initial);
  account.failing = "put";
  account.putError = error;
  return account;
}

/** The tab shows, or the network comes back, and what that sends has been answered. */
async function wake(sync: CardPicksAccountSync, ...events: ("online" | "visibilitychange")[]): Promise<void> {
  for (const event of events) (event === "online" ? window : document).dispatchEvent(new Event(event));
  await sync.settled();
}

/** Holds each `PUT` until the returned function lets the oldest one held go on. */
function holdPuts(account: FakeAccount): () => void {
  const held: (() => void)[] = [];
  const put = account.put;
  account.put = vi.fn(
    (token: string, change: CardPickPut) =>
      new Promise<CardPicksResponse>((resolve, reject) => {
        held.push(() => {
          put(token, change).then(resolve, reject);
        });
      }),
  );
  return () => {
    held.shift()?.();
  };
}

async function flush(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
  });
}

function ready(profileId: string): Account {
  return {
    kind: "ready",
    token: `tok-${profileId}`,
    me: { profile: { id: profileId, status: "active" }, needsInviteCode: false, emailVerified: true, currentMatchId: null, email: `${profileId}@example.com` },
  };
}

describe("R8985000 a pick the account has not taken is sent again", () => {
  it("R8985000 a pick that never reached the account is sent again on online and when the tab shows, then no more", async () => {
    for (const events of [["online"], ["visibilitychange"], ["online", "visibilitychange"]] as const) {
      resetCardPicksSyncForTests();
      resetCosmeticsForTests();
      window.localStorage.clear();
      const account = offlineAccount();
      const sync = start(account);
      await sync.settled();
      writeCardPick("core-004", "border", BORDER);
      await sync.settled();
      expect(account.puts).toHaveLength(1);

      // Still offline: the wake sends it, and it stays owed.
      await wake(sync, ...events);
      expect(account.puts).toHaveLength(2);

      account.failing = null;
      await wake(sync, ...events);
      expect(account.puts).toHaveLength(3);
      expect(account.puts[2]).toEqual({ cardId: "core-004", border: BORDER });
      expect(account.stored.get("core-004")).toEqual({ cardId: "core-004", border: BORDER });

      await wake(sync, ...events);
      expect(account.puts).toHaveLength(3);

      // A stopped sync hears no wake.
      account.failing = "put";
      writeCardPick("core-005", "foil", FOIL);
      await sync.settled();
      sync.stop();
      await wake(sync, ...events);
      expect(account.puts).toHaveLength(4);
    }
  });

  it("R8985000 a pick the account missed is still worn after the sync stops, starts and loads a copy without it", async () => {
    const account = offlineAccount(unreachable(), [{ cardId: "core-004", border: OTHER_BORDER, fullArt: true }]);
    const first = start(account);
    await first.settled();
    writeCardPick("core-004", "border", BORDER);
    await first.settled();
    first.stop();

    const second = start(account);
    await second.settled();
    expect(readAllCardPicks()).toEqual({ "core-004": { border: BORDER, fullArt: true } });
    expect(account.puts).toHaveLength(2);

    account.failing = null;
    await wake(second, "online");
    expect(account.stored.get("core-004")).toEqual({ cardId: "core-004", border: BORDER, fullArt: true });
    second.stop();
    await start(account).settled();
    expect(account.puts).toHaveLength(3);
    expect(readAllCardPicks()).toEqual({ "core-004": { border: BORDER, fullArt: true } });
  });

  it("R8985000 a pick made during a load the stop cut off is sent by the next sync", async () => {
    const account = fakeAccount();
    const first = start(account);
    writeCardPick("core-004", "border", BORDER);
    first.stop();
    await first.settled();
    expect(account.puts).toEqual([]);

    await start(account).settled();
    expect(account.puts).toEqual([{ cardId: "core-004", border: BORDER }]);
    expect(readAllCardPicks()).toEqual({ "core-004": { border: BORDER } });
  });

  it("R8985000 two failed picks on one card and field send only the newer", async () => {
    const account = offlineAccount(unreachable(), [{ cardId: "core-008", foil: FOIL }]);
    const sync = start(account);
    await sync.settled();
    writeCardPick("core-004", "border", BORDER);
    writeCardPick("core-004", "border", OTHER_BORDER);
    writeCardPick("core-004", "foil", FOIL);
    writeCardPick("core-008", "foil", null);
    await sync.settled();

    account.failing = null;
    account.puts.length = 0;
    await wake(sync, "online");
    expect(account.puts).toEqual([
      { cardId: "core-004", border: OTHER_BORDER, foil: FOIL },
      { cardId: "core-008", foil: null },
    ]);
    expect(account.stored.get("core-008")).toEqual({ cardId: "core-008" });
  });

  it("R8985000 a resend that cannot reach the account stops at the first card", async () => {
    const account = offlineAccount();
    const sync = start(account);
    await sync.settled();
    writeCardPick("core-004", "border", BORDER);
    writeCardPick("core-005", "foil", FOIL);
    await sync.settled();
    account.puts.length = 0;
    await wake(sync, "online");
    expect(account.puts).toEqual([{ cardId: "core-004", border: BORDER }]);
  });

  it("R8985000 a newer pick the account took is not undone by an older failed one", async () => {
    const account = offlineAccount();
    const sync = start(account);
    await sync.settled();
    writeCardPick("core-004", "border", BORDER);
    await sync.settled();
    account.failing = null;
    writeCardPick("core-004", "border", OTHER_BORDER);
    await sync.settled();
    await wake(sync, "online");
    expect(account.puts).toHaveLength(2);
    expect(account.stored.get("core-004")).toEqual({ cardId: "core-004", border: OTHER_BORDER });
  });

  it("R8985000 a resend leaves a pick whose own request is still waiting to that request", async () => {
    const account = fakeAccount();
    const release = holdPuts(account);
    const sync = start(account);
    await sync.settled();

    writeCardPick("core-004", "border", BORDER);
    await flush();
    // The wake's resend waits behind the request out; two newer picks of one field queue behind the resend.
    window.dispatchEvent(new Event("online"));
    writeCardPick("core-005", "foil", FOIL);
    writeCardPick("core-005", "foil", OTHER_FOIL);
    for (let request = 0; request < 3; request += 1) {
      release();
      await flush();
    }
    await sync.settled();
    expect(account.puts).toEqual([
      { cardId: "core-004", border: BORDER },
      { cardId: "core-005", foil: FOIL },
      { cardId: "core-005", foil: OTHER_FOIL },
    ]);
  });

  it("R8985000 a pick refused with 400 is not sent again and the account's copy replaces it", async () => {
    const account = offlineAccount(unreachable(), [{ cardId: "core-004", border: OTHER_BORDER }]);
    const sync = start(account);
    await sync.settled();
    writeCardPick("core-005", "foil", FOIL);
    await sync.settled();

    account.putError = answered(400);
    writeCardPick("core-004", "border", BORDER);
    await sync.settled();
    expect(account.calls.filter((call) => call.startsWith("load"))).toHaveLength(2);
    // The refused pick is gone; the one still owed stays worn over the copy.
    expect(readAllCardPicks()).toEqual({ "core-004": { border: OTHER_BORDER }, "core-005": { foil: FOIL } });

    account.failing = null;
    account.puts.length = 0;
    await wake(sync, "online");
    expect(account.puts).toEqual([{ cardId: "core-005", foil: FOIL }]);
  });

  it("R8985000 a signed-out screen's wake sends nothing, and a refusal after the stop reads nothing", async () => {
    let token = "tok-u1";
    const account = offlineAccount();
    const sync = startCardPicksAccountSync({ profileId: "u1", token: () => token, api: account });
    running.push(sync);
    await sync.settled();
    writeCardPick("core-004", "border", BORDER);
    await sync.settled();

    token = "";
    await wake(sync, "online");
    expect(account.puts).toHaveLength(1);

    token = "tok-u1";
    account.putError = answered(400);
    const release = holdPuts(account);
    window.dispatchEvent(new Event("online"));
    await flush();
    sync.stop();
    release();
    await sync.settled();
    expect(account.calls).toEqual(["load tok-u1", "put tok-u1", "put tok-u1"]);
  });

  it("R8985000 a 401, 429, 500 or malformed answer keeps the pick owed", async () => {
    for (const status of [401, 403, 429, 500, 200]) {
      resetCardPicksSyncForTests();
      resetCosmeticsForTests();
      window.localStorage.clear();
      const account = fakeAccount();
      const put = account.put;
      let failing = true;
      account.put = vi.fn(async (token: string, change: CardPickPut) => {
        if (!failing) return put(token, change);
        if (status === 200) return {} as CardPicksResponse;
        throw answered(status);
      });
      const sync = start(account);
      await sync.settled();
      writeCardPick("core-004", "border", BORDER);
      await sync.settled();

      failing = false;
      await wake(sync, "online");
      expect(account.stored.get("core-004"), String(status)).toEqual({ cardId: "core-004", border: BORDER });
      expect(readAllCardPicks(), String(status)).toEqual({ "core-004": { border: BORDER } });
      sync.stop();
    }
  });

  it("R8985000 one profile's owed picks are never sent for another", async () => {
    const account = fakeAccount();
    const release = holdPuts(account);
    const hook = renderHook((who: Account) => useCardPicksAccountSync(who, account), { initialProps: ready("u1") });
    await flush();
    writeCardPick("core-004", "border", BORDER);
    writeCardPick("core-005", "foil", FOIL);
    await flush();

    // One `PUT` is in flight and another queued when the account changes.
    hook.rerender(ready("u2"));
    account.failing = "put";
    release();
    await flush();
    window.dispatchEvent(new Event("online"));
    await flush();
    expect(account.calls.filter((call) => call.startsWith("put"))).toEqual(["put tok-u1"]);

    // The first profile returns: both are sent, under its own token.
    account.failing = null;
    hook.rerender(ready("u1"));
    await flush();
    release();
    await flush();
    release();
    await flush();
    expect(account.calls.filter((call) => call.startsWith("put"))).toEqual(["put tok-u1", "put tok-u1", "put tok-u1"]);
    expect(account.puts.slice(1)).toEqual([
      { cardId: "core-004", border: BORDER },
      { cardId: "core-005", foil: FOIL },
    ]);
    hook.unmount();
  });

  it("R8985000 a screen that has moved to another profile gives the last one's sync no token", () => {
    const tokens: (() => string)[] = [];
    const attach = (_profileId: string, token: () => string): (() => void) => {
      tokens.push(token);
      return () => undefined;
    };
    const seen: (string | undefined)[] = [];
    const hook = renderHook(
      (who: Account) => {
        useAccountSync(who, null, attach);
        // After the hook's own layout effect and before the effect that stops the last profile's sync.
        useLayoutEffect(() => {
          seen.push(tokens[0]?.());
        });
      },
      { initialProps: ready("u1") },
    );
    hook.rerender(ready("u2"));
    expect(seen).toEqual([undefined, ""]);
    expect(tokens[1]?.()).toBe("tok-u2");
    hook.unmount();
  });

  it("#1969 a release that comes due once the page is gone reaches for nothing, as when a test file's jsdom goes first", () => {
    vi.useFakeTimers();
    try {
      const screen = renderHook(() => useCardPicksAccountSync(ready("active"), fakeAccount([])));
      screen.unmount();
      vi.stubGlobal("window", undefined);
      vi.stubGlobal("document", undefined);
      expect(vi.getTimerCount(), "a release is due").toBeGreaterThan(0);
      expect(() => vi.runAllTimers()).not.toThrow();
    } finally {
      vi.unstubAllGlobals();
      vi.useRealTimers();
    }
  });
});
