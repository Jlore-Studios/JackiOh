// The replay player's two sources (#511), each turned into steps or a `ReplayFailure`.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";
import { AI_GATE_BUDGET } from "@jackioh/ai";
import type { PlayerId } from "@jackioh/shared";

import { DEFAULT_CARD_COSMETICS, cosmeticsOf, type CosmeticKind } from "../cards/cosmetics.ts";
import { ApiRequestError, ApiUnreachableError, API_UNREACHABLE_MESSAGE, getReplaySteps } from "../net/api.ts";
import { writeSession } from "../net/session.ts";
import type { PracticeDriverEnv } from "../practice/driver.ts";
import { createPracticeHost } from "../practice/host.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { PracticeReplayListing, PracticeStartConfig } from "../practice/protocol.ts";
import { memorySaveStore } from "../practice/saveStore.ts";
import type { PracticeReplay, PracticeSaveStore } from "../practice/saveStore.ts";
import { foldedReplaySteps } from "../test/replay.ts";
import { signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { ReplayFailure } from "./source.ts";
import { onlineFailure, onlineReplaySource, openOnlineMatchReplay, practiceFailure, practiceReplaySource } from "./sources.ts";
import type { PracticeReplayKept } from "./sources.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getReplaySteps: vi.fn() };
});

const ENV: PracticeDriverEnv = { now: () => 0, dev: true, budget: AI_GATE_BUDGET };
const HUMAN: PlayerId = "p2";

const hosts: PracticeHost[] = [];

afterEach(() => {
  for (const host of hosts.splice(0)) host.dispose();
  vi.clearAllMocks();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

function hostOn(saves: PracticeSaveStore): PracticeHost {
  const host = createPracticeHost({ forceInThread: true, env: { ...ENV, saves } });
  hosts.push(host);
  return host;
}

function config(seed: string, portraits?: PracticeStartConfig["portraits"]): PracticeStartConfig {
  return { seed, difficulty: "easy", humanSeat: HUMAN, deck: { kind: "random" }, ...(portraits === undefined ? {} : { portraits }) };
}

async function concededGame(host: PracticeHost, seed: string, portraits?: PracticeStartConfig["portraits"]): Promise<void> {
  await host.request({ type: "start", config: config(seed, portraits) });
  const done = await host.request({ type: "act", action: { type: "concede" } });
  if (done.type !== "snapshot" || done.snapshot.view.result === null) throw new Error("the conceded game did not end");
}

async function listed(host: PracticeHost): Promise<PracticeReplayListing[]> {
  const response = await host.request({ type: "replays" });
  if (response.type !== "replays") throw new Error(`expected replays, got ${response.type}`);
  return response.replays;
}

async function failureOf(page: Promise<unknown>): Promise<ReplayFailure> {
  const caught: unknown = await page.then(
    () => null,
    (cause: unknown) => cause,
  );
  if (!(caught instanceof ReplayFailure)) throw new Error(`expected a ReplayFailure, got ${String(caught)}`);
  return caught;
}

describe("the practice source", () => {
  it("the practice source pages a kept game as the worker answers it", async () => {
    const host = hostOn(memorySaveStore());
    await concededGame(host, "replay-source-kept");
    const [listing] = await listed(host);
    if (listing === undefined) throw new Error("the conceded game was not kept");
    const source = practiceReplaySource(host, listing);
    expect(source.total).toBe(listing.steps);

    const steps = [];
    while (steps.length < source.total) {
      const page = await source.page(steps.length, REPLAY_PAGE_STEPS);
      expect(page.length, "a page is never empty").toBeGreaterThan(0);
      expect(page.length).toBeLessThanOrEqual(REPLAY_PAGE_STEPS);
      expect(page[0]?.step).toBe(steps.length);
      steps.push(...page);
    }
    expect(steps.map((step) => step.step)).toEqual(Array.from({ length: listing.steps }, (_, k) => k));
    expect(steps.every((step) => step.view.viewer === HUMAN)).toBe(true);
    const answer = await host.request({ type: "replay", game: listing.game, from: 0, count: REPLAY_PAGE_STEPS });
    if (answer.type !== "replay") throw new Error("expected a replay answer");
    expect(await source.page(0, REPLAY_PAGE_STEPS)).toEqual(answer.steps);
  });

  it("a game no longer kept is expired", async () => {
    const host = hostOn(memorySaveStore());
    const failure = await failureOf(practiceReplaySource(host, { game: 99, steps: 5 }).page(0, REPLAY_PAGE_STEPS));
    expect(failure.reason).toBe("expired");
  });

  it("an earlier catalog is earlier_patch and a changed fold is rules_changed", async () => {
    const source = memorySaveStore();
    await concededGame(hostOn(source), "replay-source-unavailable");
    const [kept] = source.readReplays();
    if (kept === undefined) throw new Error("the conceded game was not kept");
    const copy = (game: number, over: Partial<PracticeReplay>): PracticeReplay => ({
      ...structuredClone(kept),
      ...over,
      summary: { ...kept.summary, game },
    });
    const host = hostOn(memorySaveStore(null, [copy(1, { catalog: "v0.0.0-earlier" }), copy(2, { hash: "00000000" }), copy(3, {})]));

    const reasons = new Map<number, string>();
    for (const game of [1, 2, 3]) {
      const outcome = await practiceReplaySource(host, { game, steps: kept.summary.steps }).page(0, REPLAY_PAGE_STEPS).then(
        () => "shown",
        (cause: unknown) => (cause instanceof ReplayFailure ? cause.reason : "not a failure"),
      );
      reasons.set(game, outcome);
    }
    expect([...reasons]).toEqual([
      [1, "earlier_patch"],
      [2, "rules_changed"],
      [3, "shown"],
    ]);
  });

  it("a game in progress is an error carrying the worker's message", async () => {
    const saves = memorySaveStore();
    const host = hostOn(saves);
    await concededGame(host, "replay-source-before");
    const [listing] = await listed(host);
    if (listing === undefined) throw new Error("the conceded game was not kept");
    await host.request({ type: "start", config: config("replay-source-in-progress") });

    const failure = await failureOf(practiceReplaySource(host, listing).page(0, REPLAY_PAGE_STEPS));
    expect(failure.reason).toBe("error");
    expect(failure.message).toMatch(/in progress/u);
  });

  it("R3976000 the practice source answers the portraits its summary holds, and null for a kept game named without them", async () => {
    const host = hostOn(memorySaveStore());
    await concededGame(host, "replay-source-portraits", { p1: "gary", p2: "shredder" });
    const [listing] = await listed(host);
    if (listing === undefined) throw new Error("the conceded game was not kept");
    expect(listing.portraits).toEqual({ p1: "gary", p2: "shredder" });
    expect(practiceReplaySource(host, listing).portraits?.()).toEqual({ p1: "gary", p2: "shredder" });

    // Named without them, or with none, the source has none; portraits naming an unknown one are none.
    expect(practiceReplaySource(host, { game: listing.game, steps: listing.steps }).portraits?.()).toBeNull();
    expect(practiceReplaySource(host, { game: listing.game, steps: listing.steps, portraits: null }).portraits?.()).toBeNull();
    const unknown = { game: listing.game, steps: listing.steps, portraits: { p1: "gary", p2: "nobody" } } as unknown as PracticeReplayKept;
    expect(practiceReplaySource(host, unknown).portraits?.()).toBeNull();
  });

  it("reads the worker's refusals by their wording, and anything else as an error", () => {
    expect(practiceFailure("practice game 4 cannot be replayed: earlier_patch").reason).toBe("earlier_patch");
    expect(practiceFailure("practice game 4 cannot be replayed: rules_changed").reason).toBe("rules_changed");
    expect(practiceFailure("no finished practice game 4 is kept on this device").reason).toBe("expired");
    const other = practiceFailure("the practice worker failed: boom");
    expect([other.reason, other.message]).toEqual(["error", "the practice worker failed: boom"]);
  });
});

describe("the online source", () => {
  const TOKEN = "token-p1";
  const steps = foldedReplaySteps();
  const listing = { matchId: "m-1", steps: steps.length };

  beforeEach(() => {
    signIn(TOKEN);
  });

  it("the online source asks getReplaySteps for the page", async () => {
    vi.mocked(getReplaySteps).mockResolvedValue({
      matchId: "m-1",
      from: REPLAY_PAGE_STEPS,
      steps: steps.slice(REPLAY_PAGE_STEPS, 2 * REPLAY_PAGE_STEPS),
      total: steps.length,
    });
    const source = onlineReplaySource(listing);
    expect(source.total).toBe(steps.length);
    expect(await source.page(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS)).toEqual(steps.slice(REPLAY_PAGE_STEPS, 2 * REPLAY_PAGE_STEPS));
    expect(getReplaySteps).toHaveBeenCalledWith(TOKEN, "m-1", REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS);
  });

  it("410 gone is expired", async () => {
    vi.mocked(getReplaySteps).mockRejectedValue(new ApiRequestError(410, { code: "gone", message: "expired" }));
    const failure = await failureOf(onlineReplaySource(listing).page(0, REPLAY_PAGE_STEPS));
    expect(failure.reason).toBe("expired");
  });

  it("422 replay_unavailable carries its reason", async () => {
    for (const reason of ["earlier_patch", "rules_changed"] as const) {
      vi.mocked(getReplaySteps).mockRejectedValue(
        new ApiRequestError(422, { code: "replay_unavailable", message: `this replay cannot be shown: ${reason}`, details: { reason } }),
      );
      const failure = await failureOf(onlineReplaySource(listing).page(0, REPLAY_PAGE_STEPS));
      expect(failure.reason).toBe(reason);
    }
    const nameless = onlineFailure(new ApiRequestError(422, { code: "replay_unavailable", message: "no reason given" }));
    expect([nameless.reason, nameless.message]).toEqual(["error", "no reason given"]);
  });

  it("an unreachable server is an error with its message", async () => {
    vi.mocked(getReplaySteps).mockRejectedValue(new ApiUnreachableError(new Error("Failed to fetch")));
    const failure = await failureOf(onlineReplaySource(listing).page(0, REPLAY_PAGE_STEPS));
    expect([failure.reason, failure.message]).toEqual(["error", API_UNREACHABLE_MESSAGE]);

    const limited = onlineFailure(new ApiRequestError(429, { code: "rate_limited", message: "slow down" }));
    expect([limited.reason, limited.message]).toEqual(["error", "slow down"]);
  });

  it("R1834003 a page's loadouts merge into the source's, and a match from before them wears the defaults", async () => {
    const item = (kind: CosmeticKind): string => cosmeticsOf(kind).find((cosmetic) => !cosmetic.default)?.id ?? "";
    const theirs = { ...DEFAULT_CARD_COSMETICS, table: item("table"), border: item("border") };
    const loadouts = { p1: DEFAULT_CARD_COSMETICS, p2: theirs };
    const page = (from: number, cardLoadouts: unknown) => ({
      matchId: "m-1",
      from,
      steps: steps.slice(from, from + REPLAY_PAGE_STEPS),
      total: steps.length,
      loadouts,
      cardLoadouts,
    });
    vi.mocked(getReplaySteps)
      .mockResolvedValueOnce(page(0, [{ seat: "p2", cards: [{ cardId: "core-004", foil: item("foil") }] }]))
      .mockResolvedValueOnce(
        page(REPLAY_PAGE_STEPS, [
          { seat: "p1", cards: [{ cardId: "core-008", fullArt: true }] },
          { seat: "p2", cards: [{ cardId: "core-005", finish: item("finish") }] },
          { seat: "p3", cards: [{ cardId: "core-006" }] },
        ]),
      );
    const source = onlineReplaySource(listing);
    expect(source.loadouts?.()).toBeNull();

    await source.page(0, REPLAY_PAGE_STEPS);
    expect(source.loadouts?.()).toEqual({
      p1: { seat: DEFAULT_CARD_COSMETICS, cards: {} },
      p2: { seat: theirs, cards: { "core-004": { foil: item("foil") } } },
    });
    // A later page adds to the earlier ones' cards; a malformed entry (seat p3) is skipped.
    await source.page(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS);
    expect(source.loadouts?.()).toEqual({
      p1: { seat: DEFAULT_CARD_COSMETICS, cards: { "core-008": { fullArt: true } } },
      p2: { seat: theirs, cards: { "core-004": { foil: item("foil") }, "core-005": { finish: item("finish") } } },
    });

    // A finished match's first page, fetched to open it, counts as well.
    vi.mocked(getReplaySteps).mockResolvedValueOnce(page(0, [{ seat: "p2", cards: [{ cardId: "core-004", foil: item("foil") }] }]));
    const opened = await openOnlineMatchReplay("m-1");
    expect(opened.loadouts?.()?.p2).toEqual({ seat: theirs, cards: { "core-004": { foil: item("foil") } } });

    // A page that names no loadouts (a match from before R1834002) wears every kind's default.
    vi.mocked(getReplaySteps).mockResolvedValueOnce({ matchId: "m-1", from: 0, steps: steps.slice(0, REPLAY_PAGE_STEPS), total: steps.length });
    const old = onlineReplaySource(listing);
    await old.page(0, REPLAY_PAGE_STEPS);
    expect(old.loadouts?.()).toEqual({ p1: { seat: DEFAULT_CARD_COSMETICS, cards: {} }, p2: { seat: DEFAULT_CARD_COSMETICS, cards: {} } });
  });

  it("R3976000 an online source answers the first page's portraits, a match id's first page counts, and a page naming none or an unknown one leaves null", async () => {
    const PORTRAITS = { p1: "gary", p2: "shredder" };
    const page = (from: number, portraits?: unknown) => ({
      matchId: "m-1",
      from,
      steps: steps.slice(from, from + REPLAY_PAGE_STEPS),
      total: steps.length,
      ...(portraits === undefined ? {} : { portraits }),
    });
    vi.mocked(getReplaySteps).mockResolvedValueOnce(page(0, PORTRAITS)).mockResolvedValueOnce(page(REPLAY_PAGE_STEPS, PORTRAITS));
    const source = onlineReplaySource(listing);
    expect(source.portraits?.()).toBeNull();
    await source.page(0, REPLAY_PAGE_STEPS);
    const first = source.portraits?.();
    expect(first).toEqual(PORTRAITS);
    // A later page keeps the one object, so the board's props do not change under it.
    await source.page(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS);
    expect(source.portraits?.()).toBe(first);

    // A finished match's first page names them before any later page.
    vi.mocked(getReplaySteps).mockResolvedValueOnce(page(0, PORTRAITS));
    const opened = await openOnlineMatchReplay("m-1");
    expect(opened.portraits?.()).toEqual(PORTRAITS);
    expect(getReplaySteps).toHaveBeenCalledTimes(3);

    // An older server's page names none, and a page naming an unknown portrait is read as none.
    for (const portraits of [undefined, { p1: "gary", p2: "nobody" }, ["gary", "shredder"], "gary"]) {
      vi.mocked(getReplaySteps).mockResolvedValueOnce(page(0, portraits));
      const old = onlineReplaySource(listing);
      await old.page(0, REPLAY_PAGE_STEPS);
      expect(old.portraits?.(), JSON.stringify(portraits)).toBeNull();
    }
  });
});

describe("R194 the online source's pages read the session", () => {
  const OLD = "access-old";
  const NEW = "access-new";
  const steps = foldedReplaySteps();
  const listing = { matchId: "m-1", steps: steps.length };
  const unauthorized = new ApiRequestError(401, { code: "unauthorized", message: "sign in first" });
  const notYet = new ApiRequestError(409, { code: "conflict", message: "this match has not finished" });
  /** The two ways to a source: a `/replays` row, and a match id, whose first page opens it. */
  const WAYS = [
    { name: "a listed row", open: () => Promise.resolve(onlineReplaySource(listing)) },
    { name: "a match id", open: () => openOnlineMatchReplay("m-1") },
  ];

  const pageAt = (from: number) => ({
    matchId: "m-1",
    from,
    steps: steps.slice(from, from + REPLAY_PAGE_STEPS),
    total: steps.length,
  });
  /** The token each page was asked with, in order. */
  const tokens = (): string[] => vi.mocked(getReplaySteps).mock.calls.map((call) => call[0]);

  /** A session the provider can renew (R194), which `signIn`'s is not; the renewal is answered `refresh`. */
  function renewable(refresh: Reply): StubServer {
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    writeSession({ accessToken: OLD, refreshToken: "refresh-old" });
    return stubServer((call) => (call.path === "/auth/v1/token" ? refresh : undefined));
  }

  /** The server refuses `OLD`, as it does an expired token. */
  function refuseOld(): void {
    vi.mocked(getReplaySteps).mockImplementation((token, _matchId, from) =>
      token === OLD ? Promise.reject(unauthorized) : Promise.resolve(pageAt(from)),
    );
  }

  it.each(WAYS)("R194 a later page carries the session's token as it is then ($name)", async ({ open }) => {
    signIn(OLD);
    vi.mocked(getReplaySteps).mockImplementation((_token, _matchId, from) => Promise.resolve(pageAt(from)));
    const source = await open();
    await source.page(0, REPLAY_PAGE_STEPS);

    // Renewed beside the replay, as the shell does near expiry.
    writeSession({ accessToken: NEW });
    expect(await source.page(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS)).toEqual(pageAt(REPLAY_PAGE_STEPS).steps);
    expect(tokens()).toEqual([OLD, NEW]);
  });

  it.each(WAYS)("R194 a later page answered 401 renews the session once, is asked again and returns its steps ($name)", async ({ open }) => {
    const server = renewable({
      status: 200,
      body: { access_token: NEW, refresh_token: "refresh-new", expires_in: 3600, user: { id: "user-1" } },
    });
    vi.mocked(getReplaySteps).mockImplementation((_token, _matchId, from) => Promise.resolve(pageAt(from)));
    const source = await open();
    await source.page(0, REPLAY_PAGE_STEPS);

    refuseOld();
    expect(await source.page(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS)).toEqual(pageAt(REPLAY_PAGE_STEPS).steps);
    expect(tokens()).toEqual([OLD, OLD, NEW]);
    expect(server.to("POST", "/auth/v1/token")).toHaveLength(1);
  });

  it("R194 a refused renewal fails a page, and opening, as an error that says to sign in", async () => {
    const wait = vi.fn(() => Promise.resolve());
    refuseOld();
    for (const load of [
      () => onlineReplaySource(listing).page(0, REPLAY_PAGE_STEPS),
      () => openOnlineMatchReplay("m-1", wait),
    ]) {
      renewable({ status: 400, body: { error: "invalid_grant" } });
      const failure = await failureOf(load());
      expect([failure.reason, failure.message]).toEqual(["error", "Sign in to continue."]);
    }
    expect(tokens()).toEqual([OLD, OLD]);
    expect(wait).not.toHaveBeenCalled();
  });

  it("R194 with no session a page, and opening, fail at once and ask the server nothing", async () => {
    const wait = vi.fn(() => Promise.resolve());
    for (const load of [
      () => onlineReplaySource(listing).page(0, REPLAY_PAGE_STEPS),
      () => openOnlineMatchReplay("m-1", wait),
    ]) {
      const failure = await failureOf(load());
      expect([failure.reason, failure.message]).toEqual(["error", "Sign in to continue."]);
    }
    expect(getReplaySteps).not.toHaveBeenCalled();
    expect(wait).not.toHaveBeenCalled();
  });

  it("R194 opening asks each attempt with the session as it is then", async () => {
    signIn(OLD);
    vi.mocked(getReplaySteps).mockRejectedValueOnce(notYet).mockResolvedValueOnce(pageAt(0));
    await openOnlineMatchReplay("m-1", () => {
      writeSession({ accessToken: NEW });
      return Promise.resolve();
    });
    expect(tokens()).toEqual([OLD, NEW]);
  });
});
