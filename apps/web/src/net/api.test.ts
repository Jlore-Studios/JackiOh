// R2124000: `net/api.ts`'s spends go with an `Idempotency-Key`: a press mints one, its retries send it
// again, and any server answer but a 429 (which ran nothing) ends the press; reads send none. Each spend
// is out from its press until it settles (R2378000). The keys live in the module for the page's life,
// so each test presses with a body of its own. Open all is one spend (R3212000); the deck workshop's
// sync is none (R3212001).

import { afterEach, describe, expect, it, vi } from "vitest";

import { API_REQUEST_TIMEOUT_SECONDS, GLOBAL_PACK_NAME } from "@jackioh/server-config";

import {
  ApiRequestError,
  ApiUnreachableError,
  KEEPALIVE_BODY_MAX_BYTES,
  apiRequest,
  buyChase,
  buyPack,
  claimAllNews,
  claimNews,
  getNews,
  getPacks,
  isQueueMode,
  keptPaths,
  openAllPacks,
  openCosmeticPack,
  openPack,
  putPlayerSettings,
  redeemCardToken,
  redeemCosmeticToken,
  replaceQuest,
  retryAfterMsOf,
  saveUsername,
  syncDecks,
  type DeckSyncInput,
  type DecksResponse,
  type PacksResponse,
  type PlayerSettingsGroup,
  type SavedDeck,
  type SavedTrio,
  type TrioSlots,
} from "./api.ts";
import { cachedRead, rememberRead } from "./readCache.ts";
import { spendOutNow } from "./spending.ts";
import { openedPack, packsInfo } from "../packs/fixtures.ts";
import { jsonResponse } from "../test/stubServer.ts";

const TOKEN = "tok-r2124000";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/u;

type Reply = { status: number; body?: unknown } | "hang" | "fail";

type Sent = { path: string; key: string | undefined; method: string | undefined; body: unknown; keepalive: boolean };

/** One reply per call, in order; records each call's path, key, method, parsed body and `keepalive`. */
function stubFetch(replies: Reply[]): Sent[] {
  const sent: Sent[] = [];
  const queue = [...replies];
  vi.stubGlobal(
    "fetch",
    vi.fn<(input: string, init?: RequestInit) => Promise<Response>>((input, init) => {
      const headers = init?.headers as Record<string, string> | undefined;
      sent.push({
        path: new URL(input).pathname,
        key: headers?.["idempotency-key"],
        method: init?.method,
        body: typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined,
        keepalive: init?.keepalive === true,
      });
      const reply = queue.shift() ?? { status: 200, body: {} };
      if (reply === "hang") return new Promise<Response>(() => undefined);
      if (reply === "fail") return Promise.reject(new TypeError("Failed to fetch"));
      return Promise.resolve(jsonResponse(reply.status, reply.body));
    }),
  );
  return sent;
}

function refused(status: number, code: string): Reply {
  return { status, body: { error: { code, message: code } } };
}

const BOUGHT = { status: 200, body: { pack: "Core", jlore: 0, unopened: 1 } };

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("isQueueMode", () => {
  it("names the three queue modes and nothing else (#2160)", () => {
    for (const mode of ["bo1", "bo3", "random", "jlards"]) expect(isQueueMode(mode)).toBe(true);
    for (const value of ["bo5", "", "BO1", null, undefined, 1, { mode: "bo1" }]) expect(isQueueMode(value)).toBe(false);
  });
});

describe("R2124000 a spend runs once", () => {
  it("R2124000 a retry after a timeout sends the same key and the next press a new one", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const sent = stubFetch(["hang", BOUGHT, BOUGHT]);

    const first = buyPack(TOKEN, "r2124000-timeout").then(
      () => null,
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(API_REQUEST_TIMEOUT_SECONDS * 1000);
    expect(await first).toBeInstanceOf(ApiUnreachableError);

    await expect(buyPack(TOKEN, "r2124000-timeout")).resolves.toEqual(BOUGHT.body);
    await expect(buyPack(TOKEN, "r2124000-timeout")).resolves.toEqual(BOUGHT.body);

    expect(sent.map((call) => call.path)).toEqual(["/api/packs/buy", "/api/packs/buy", "/api/packs/buy"]);
    const [timedOut, retry, nextPress] = sent.map((call) => call.key);
    expect(timedOut).toMatch(UUID);
    expect(retry).toBe(timedOut);
    expect(nextPress).toMatch(UUID);
    expect(nextPress).not.toBe(timedOut);
  });

  it("R2124000 two calls of one press while it is out send one key", async () => {
    const sent = stubFetch([BOUGHT, BOUGHT, BOUGHT]);

    await Promise.all([buyPack(TOKEN, "r2124000-twice"), buyPack(TOKEN, "r2124000-twice")]);
    await buyPack(TOKEN, "r2124000-twice");

    const [first, second, next] = sent.map((call) => call.key);
    expect(first).toMatch(UUID);
    expect(second).toBe(first);
    expect(next).not.toBe(first);
  });

  it("R2124000 a failed transport keeps the key for the retry", async () => {
    const sent = stubFetch(["fail", { status: 200, body: {} }]);

    await expect(openPack(TOKEN, "r2124000-transport")).rejects.toBeInstanceOf(ApiUnreachableError);
    await expect(openPack(TOKEN, "r2124000-transport")).resolves.toEqual({});

    expect(sent.map((call) => call.path)).toEqual(["/api/packs/open", "/api/packs/open"]);
    expect(sent[0]?.key).toMatch(UUID);
    expect(sent[1]?.key).toBe(sent[0]?.key);
  });

  it("R2124000 a quest replace sends a key, a retry of it the same one, another quest a new one", async () => {
    const sent = stubFetch(["fail", { status: 200, body: {} }, { status: 200, body: {} }]);

    await expect(replaceQuest(TOKEN, "r2124000-quest-a")).rejects.toBeInstanceOf(ApiUnreachableError);
    await replaceQuest(TOKEN, "r2124000-quest-a");
    await replaceQuest(TOKEN, "r2124000-quest-b");

    expect(sent.map((call) => call.path)).toEqual([
      "/api/quests/r2124000-quest-a/replace",
      "/api/quests/r2124000-quest-a/replace",
      "/api/quests/r2124000-quest-b/replace",
    ]);
    expect(sent[0]?.key).toMatch(UUID);
    expect(sent[1]?.key).toBe(sent[0]?.key);
    expect(sent[2]?.key).toMatch(UUID);
    expect(sent[2]?.key).not.toBe(sent[0]?.key);
  });

  it("R2124000 a server error keeps the key for the retry", async () => {
    const sent = stubFetch([refused(500, "internal"), refused(503, "unavailable"), { status: 200, body: {} }]);

    await expect(redeemCardToken(TOKEN, "r2124000-server-error")).rejects.toBeInstanceOf(ApiRequestError);
    await expect(redeemCardToken(TOKEN, "r2124000-server-error")).rejects.toBeInstanceOf(ApiRequestError);
    await expect(redeemCardToken(TOKEN, "r2124000-server-error")).resolves.toEqual({});

    const keys = sent.map((call) => call.key);
    expect(keys[0]).toMatch(UUID);
    expect(keys).toEqual([keys[0], keys[0], keys[0]]);
  });

  it("R2124000 a refusal is an answer, so the next press sends a new key", async () => {
    const sent = stubFetch([refused(409, "conflict"), refused(422, "idempotency_key_reused"), BOUGHT]);

    await expect(buyPack(TOKEN, "r2124000-refused")).rejects.toMatchObject({ status: 409, code: "conflict" });
    await expect(buyPack(TOKEN, "r2124000-refused")).rejects.toMatchObject({ status: 422, code: "idempotency_key_reused" });
    await expect(buyPack(TOKEN, "r2124000-refused")).resolves.toEqual(BOUGHT.body);

    const keys = sent.map((call) => call.key);
    for (const key of keys) expect(key).toMatch(UUID);
    expect(new Set(keys).size).toBe(3);
  });

  it("R2124000 another body is another press", async () => {
    const sent = stubFetch(["fail", BOUGHT, BOUGHT]);

    await expect(buyPack(TOKEN, "r2124000-body-a")).rejects.toBeInstanceOf(ApiUnreachableError);
    await buyPack(TOKEN, "r2124000-body-b");
    await buyPack(TOKEN, "r2124000-body-a");

    const [firstA, b, retryA] = sent.map((call) => call.key);
    expect(b).toMatch(UUID);
    expect(b).not.toBe(firstA);
    expect(retryA).toBe(firstA);
  });

  it("R2124000 every spend sends a key and a read sends none", async () => {
    const sent = stubFetch([]);

    await buyPack(TOKEN, "r2124000-every");
    await openPack(TOKEN, "r2124000-every");
    await redeemCardToken(TOKEN, "r2124000-every");
    await redeemCosmeticToken(TOKEN, "Rare", "r2124000-every");
    await openCosmeticPack(TOKEN);
    await buyChase(TOKEN, "r2124000-every");
    await getPacks(TOKEN);

    expect(sent.map((call) => call.path)).toEqual([
      "/api/packs/buy",
      "/api/packs/open",
      "/api/tokens/redeem-card",
      "/api/tokens/redeem-cosmetic",
      "/api/cosmetic-packs/open",
      "/api/cosmetic-packs/chase",
      "/api/packs",
    ]);
    const spends = sent.slice(0, -1).map((call) => call.key);
    for (const key of spends) expect(key).toMatch(UUID);
    expect(new Set(spends).size).toBe(spends.length);
    expect(sent.at(-1)?.key).toBeUndefined();
  });

  it("R2875000 claimNews sends an Idempotency-Key and getNews none", async () => {
    const news = { id: "r2875000 patch", kind: "patch", version: "0.6.0", title: "Patch 0.6.0", summary: "", postedAt: 1 };
    const answer = { status: 200, body: { news: [{ ...news, reward: { kind: "jlore", amount: 100 }, claimed: true }] } };
    const sent = stubFetch([answer, answer]);

    await expect(claimNews(TOKEN, news.id)).resolves.toEqual(answer.body);
    await getNews(TOKEN);

    expect(sent.map((call) => call.path)).toEqual(["/api/news/r2875000%20patch/claim", "/api/news"]);
    expect(sent[0]?.key).toMatch(UUID);
    expect(sent[1]?.key).toBeUndefined();
  });

  it("R3191000 claimAllNews is one spend with an Idempotency-Key of its own each press", async () => {
    const news = { id: "patch-0-6-0", kind: "patch", version: "0.6.0", title: "Patch 0.6.0", summary: "", postedAt: 1 };
    const answer = { status: 200, body: { news: [{ ...news, reward: { kind: "jlore", amount: 100 }, claimed: true }] } };
    const sent = stubFetch([answer, answer]);

    await expect(claimAllNews(TOKEN)).resolves.toEqual(answer.body);
    await claimAllNews(TOKEN);

    expect(sent.map((call) => call.path)).toEqual(["/api/news/claim-all", "/api/news/claim-all"]);
    expect(sent[0]?.key).toMatch(UUID);
    expect(sent[1]?.key).toMatch(UUID);
    expect(sent[1]?.key).not.toBe(sent[0]?.key);
  });

  it("R3212000 openAllPacks is one spend with an Idempotency-Key of its own each press", async () => {
    rememberRead(TOKEN, keptPaths.packs, packsInfo());
    const last = { ...openedPack(), unopened: 0, pity: { epic: 1, legendary: 2, mythic: 3 } };
    const answer = { status: 200, body: { openings: [{ ...openedPack(), unopened: 1 }, last] } };
    const sent = stubFetch([answer, answer]);

    const opening = openAllPacks(TOKEN, "Core", 2);
    expect(spendOutNow(), "out from the press").toBe(true);
    await expect(opening).resolves.toEqual(answer.body);
    const kept = cachedRead<PacksResponse>(TOKEN, keptPaths.packs);
    expect(kept?.unopened, "the last opening's count, a kind with none left dropped").toEqual([{ pack: GLOBAL_PACK_NAME, count: 1 }]);
    expect(kept?.pity).toEqual(last.pity);
    await openAllPacks(TOKEN, "Core", 2);

    expect(sent.map((call) => `${String(call.method)} ${call.path}`)).toEqual(["POST /api/packs/open-all", "POST /api/packs/open-all"]);
    expect(sent[0]?.body).toEqual({ pack: "Core", count: 2 });
    expect(sent[0]?.key).toMatch(UUID);
    expect(sent[1]?.key).toMatch(UUID);
    expect(sent[1]?.key).not.toBe(sent[0]?.key);
  });
});

describe("R5817000 buying several packs in one spend", () => {
  it("R5817000 buyPack sends its count in the request body", async () => {
    const sent = stubFetch([
      { status: 200, body: BOUGHT.body },
      { status: 200, body: BOUGHT.body },
    ]);

    await buyPack(TOKEN, "Core", 3);
    await buyPack(TOKEN, "Core");

    expect(sent.map((call) => call.path)).toEqual(["/api/packs/buy", "/api/packs/buy"]);
    expect(sent.map((call) => call.body)).toEqual([
      { pack: "Core", count: 3 },
      { pack: "Core", count: 1 },
    ]);
  });
});

describe("R3212001 the deck workshop's sync", () => {
  it("R3212001 syncDecks is one POST that folds every item into the kept decks", async () => {
    const deck = (id: string, name: string): SavedDeck => ({ id, name, cards: [], catalogVersion: "v", portrait: null, createdAt: 1, updatedAt: 1 });
    const trio = (id: string, deckIds: TrioSlots): SavedTrio => ({ id, name: id, deckIds, createdAt: 1, updatedAt: 1 });
    rememberRead(TOKEN, keptPaths.decks, {
      catalogVersion: "v",
      decks: [deck("d-1", "One"), deck("d-2", "Two"), deck("d-3", "Three")],
      trios: [trio("t-1", ["d-1", "d-2", null]), trio("t-2", [null, null, null])],
      limits: { decks: 10, trios: 5, nameLength: 20 },
    } satisfies DecksResponse);
    const input: DeckSyncInput = {
      decks: [
        { id: "d-1", name: "Renamed", cards: [], catalogVersion: "v" },
        { id: "d-4", name: "Four", cards: [], catalogVersion: "v" },
      ],
      trios: [{ id: "t-3", name: "t-3", deckIds: ["d-1", null, null] }],
      deletedTrios: ["t-2"],
      deletedDecks: ["d-2"],
    };
    const answer = {
      decks: [
        { id: "d-1", deck: deck("d-1", "Renamed") },
        { id: "d-4", status: 409, error: { code: "conflict", message: "You already have 10 decks.", details: { limit: 10 } } },
      ],
      trios: [{ id: "t-3", trio: trio("t-3", ["d-1", null, null]) }],
      deletedTrios: [{ id: "t-2", deleted: true }],
      deletedDecks: [{ id: "d-2", deleted: true }],
    };
    const sent = stubFetch([{ status: 200, body: answer }]);

    const syncing = syncDecks(TOKEN, input, { keepalive: true });
    expect(spendOutNow(), "not a spend").toBe(false);
    await expect(syncing).resolves.toEqual(answer);

    expect(sent).toEqual([{ path: "/api/decks/sync", key: undefined, method: "POST", body: input, keepalive: true }]);
    const kept = cachedRead<DecksResponse>(TOKEN, keptPaths.decks);
    expect(kept?.decks.map((entry) => `${entry.id}:${entry.name}`), "a refused deck is not kept").toEqual(["d-1:Renamed", "d-3:Three"]);
    expect(kept?.trios.map((entry) => entry.id)).toEqual(["t-1", "t-3"]);
    expect(kept?.trios[0]?.deckIds, "the deleted deck's slot empties (R252)").toEqual(["d-1", null, null]);
  });
});

describe("R9031000 a save outlives its page", () => {
  const saved = { status: 200, body: { settings: { groups: {} } } };
  const groupsNamed = (name: string): Record<string, PlayerSettingsGroup> => ({ audio: { at: 1, values: { name } } });
  /** The bytes of a settings save's body beside the name's own. */
  const frame = JSON.stringify({ groups: groupsNamed("") }).length;

  it("R9031000 putPlayerSettings sends keepalive when asked", async () => {
    const sent = stubFetch([saved, saved]);
    const groups = groupsNamed("a");

    await putPlayerSettings(TOKEN, groups, { keepalive: true });
    await putPlayerSettings(TOKEN, groups);

    expect(sent).toEqual([
      { path: "/api/settings", key: undefined, method: "PUT", body: { groups }, keepalive: true },
      { path: "/api/settings", key: undefined, method: "PUT", body: { groups }, keepalive: false },
    ]);
  });

  it("R9031000 a body over KEEPALIVE_BODY_MAX_BYTES goes without keepalive and still saves", async () => {
    const atLimit = "a".repeat(KEEPALIVE_BODY_MAX_BYTES - frame);
    // Two bytes a character: under the limit in characters, over it in bytes.
    const wide = "é".repeat(Math.ceil((KEEPALIVE_BODY_MAX_BYTES - frame + 1) / 2));
    expect(frame + wide.length).toBeLessThan(KEEPALIVE_BODY_MAX_BYTES);
    const sent = stubFetch([saved, saved, saved]);

    for (const name of [atLimit, `${atLimit}a`, wide]) {
      await expect(putPlayerSettings(TOKEN, groupsNamed(name), { keepalive: true })).resolves.toEqual({ groups: {} });
    }

    expect(sent.map((call) => call.keepalive)).toEqual([true, false, false]);
    expect(sent.map((call) => call.body)).toEqual([atLimit, `${atLimit}a`, wide].map((name) => ({ groups: groupsNamed(name) })));
  });
});

describe("R2378000 one spend at a time", () => {
  it("R2378000 a 429 ran nothing, so the press keeps its key", async () => {
    const sent = stubFetch([refused(429, "rate_limited"), BOUGHT]);

    await expect(buyPack(TOKEN, "r2378000-busy")).rejects.toMatchObject({ status: 429, code: "rate_limited" });
    await expect(buyPack(TOKEN, "r2378000-busy")).resolves.toEqual(BOUGHT.body);

    const [refusedKey, retryKey] = sent.map((call) => call.key);
    expect(refusedKey).toMatch(UUID);
    expect(retryKey).toBe(refusedKey);
  });

  it("R2378000 a spend is out from its press until its answer or its failure", async () => {
    stubFetch([BOUGHT, "fail"]);
    expect(spendOutNow()).toBe(false);

    const bought = buyPack(TOKEN, "r2378000-out");
    expect(spendOutNow(), "out from the press").toBe(true);
    await bought;
    expect(spendOutNow(), "in again on its answer").toBe(false);

    const failed = openPack(TOKEN, "r2378000-out");
    expect(spendOutNow()).toBe(true);
    await expect(failed).rejects.toBeInstanceOf(ApiUnreachableError);
    expect(spendOutNow(), "in again on its failure").toBe(false);
  });
});

describe("R1435 saving a username", () => {
  const OWN = { name: "Player#4", nextChangeAt: null, promptOwed: false };

  it("R1435 the no-op save's 200 resolves to the caller's own username, not the verdict beside it", async () => {
    const verdict = { ok: false, reason: "unchanged", message: "That's already your username." };
    const sent = stubFetch([{ status: 200, body: { username: OWN, preview: verdict } }]);

    await expect(saveUsername(TOKEN, "Player#4")).resolves.toEqual(OWN);
    expect(sent[0]).toMatchObject({ path: "/api/username", method: "PUT", body: { username: "Player#4" } });
  });
});

describe("send removes its abort listener", () => {
  it("removes the abort listener when the request settles", async () => {
    stubFetch([{ status: 200, body: { username: { name: "Player#4", nextChangeAt: null, promptOwed: false } } }]);
    const controller = new AbortController();
    const added = vi.spyOn(controller.signal, "addEventListener");
    const removed = vi.spyOn(controller.signal, "removeEventListener");

    await apiRequest("/api/username", {
      method: "PUT",
      token: TOKEN,
      body: { username: "Player#4" },
      signal: controller.signal,
    });

    expect(added).toHaveBeenCalledWith("abort", expect.any(Function), expect.anything());
    const handler = added.mock.calls[0]?.[1];
    expect(removed).toHaveBeenCalledWith("abort", handler);
  });

  it("removes the abort listener when the request fails", async () => {
    stubFetch(["fail"]);
    const controller = new AbortController();
    const added = vi.spyOn(controller.signal, "addEventListener");
    const removed = vi.spyOn(controller.signal, "removeEventListener");

    await expect(
      apiRequest("/api/username", {
        method: "PUT",
        token: TOKEN,
        body: { username: "Player#4" },
        signal: controller.signal,
      }),
    ).rejects.toBeInstanceOf(ApiUnreachableError);

    expect(added).toHaveBeenCalledWith("abort", expect.any(Function), expect.anything());
    const handler = added.mock.calls[0]?.[1];
    expect(removed).toHaveBeenCalledWith("abort", handler);
  });

  it("an outer abort mid-flight rejects as unreachable and still removes the abort listener", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    stubFetch(["hang"]);
    const controller = new AbortController();
    const reason = new Error("the page went away");
    const added = vi.spyOn(controller.signal, "addEventListener");
    const removed = vi.spyOn(controller.signal, "removeEventListener");

    const outcome = apiRequest("/api/username", {
      method: "PUT",
      token: TOKEN,
      body: { username: "Player#4" },
      signal: controller.signal,
    }).then(
      () => "resolved",
      (cause: unknown) => cause,
    );
    controller.abort(reason);

    const error = await outcome;
    expect(error).toBeInstanceOf(ApiUnreachableError);
    expect((error as ApiUnreachableError).transportError).toBe(reason);
    expect(added).toHaveBeenCalledWith("abort", expect.any(Function), expect.anything());
    const handler = added.mock.calls[0]?.[1];
    expect(removed).toHaveBeenCalledWith("abort", handler);
  });
});

describe("send shares one wait for headers and body", () => {
  it("maps a mid-body stall to ApiUnreachableError and still sends keepalive", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const sent: { path: string; keepalive: boolean }[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: string, init?: RequestInit) => {
        sent.push({ path: new URL(input).pathname, keepalive: init?.keepalive === true });
        const response = jsonResponse(200, { decks: [] });
        vi.spyOn(response, "text").mockReturnValue(new Promise<string>(() => {}));
        return Promise.resolve(response);
      }),
    );

    const outcome = apiRequest("/api/decks/sync", {
      method: "POST",
      token: TOKEN,
      body: { decks: [] },
      keepalive: true,
    }).then(
      () => "resolved",
      (cause: unknown) => cause,
    );
    await vi.advanceTimersByTimeAsync(API_REQUEST_TIMEOUT_SECONDS * 1000);

    expect(await outcome).toBeInstanceOf(ApiUnreachableError);
    expect(sent).toEqual([{ path: "/api/decks/sync", keepalive: true }]);
  });

  it("a slow body after fast headers resolves when the whole answer lands in time", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => jsonResponse(200, { decks: [] })),
    );

    await expect(
      apiRequest("/api/decks/sync", { method: "POST", token: TOKEN, body: { decks: [] }, keepalive: true }),
    ).resolves.toEqual({ decks: [] });
  });
});

describe("R192 retryAfterMsOf", () => {
  const refusal = (code: string, details?: unknown): ApiRequestError =>
    new ApiRequestError(429, { code, message: "slow down", ...(details === undefined ? {} : { details }) });

  it.each([
    ["a stated wait", refusal("rate_limited", { retryAfterMs: 3_600_000 }), 3_600_000],
    ["a wait already over", refusal("rate_limited", { retryAfterMs: 0 }), 0],
    ["another refusal's details", refusal("unavailable", { retryAfterMs: 5 }), null],
    ["no details", refusal("rate_limited"), null],
    ["a wait that is no number", refusal("rate_limited", { retryAfterMs: "soon" }), null],
    ["another error", new Error("rate_limited"), null],
    ["an object of the same shape", { code: "rate_limited", details: { retryAfterMs: 5 } }, null],
    ["nothing", undefined, null],
  ] as const)("R192 B22 reads %s", (_what, cause, wait) => {
    expect(retryAfterMsOf(cause)).toBe(wait);
  });
});
