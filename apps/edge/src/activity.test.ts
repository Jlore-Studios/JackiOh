// #6002: the object's own count of what it has open with the container, the log line naming each renewal's
// cause, and, with a fake library that keeps 0.3.7's idle timer and count, that the container stops
// `SLEEP_AFTER` after the last client request.

import { afterEach, beforeEach, describe, expect, it, vi, type MockInstance } from "vitest";

import {
  ACTIVITY_JUST_CLOSED_MS,
  ACTIVITY_LOG_EVERY_MS,
  ANSWER_STALL_MS,
  Activity,
  activityCause,
  isPersonCause,
  track,
  type ActivityLog,
} from "./activity.ts";
import { FAKE_SOCKETS, FakeContainer, FakeSocket, fakePair, socketAnswer } from "./container.fake.ts";
import { DAILY_NEXT_DUE_KEY, SLEEP_AFTER, Server } from "./index.ts";
import { DAILY_NEXT_PATH, DAILY_SWEEP_PATH, DASHBOARD_SUMMARY_PATH, HEALTH_PATH, READY_PATH, settingsFingerprint } from "./routing.ts";

vi.mock("@cloudflare/containers", async () => ({ Container: (await import("./container.fake.ts")).FakeContainer }));
// Cloudflare's runtime module, for an entrypoint index.ts may export beside `Server` (#6022); unused here.
vi.mock("cloudflare:workers", () => ({
  WorkerEntrypoint: class {},
}));

const MINUTE = 60_000;
/**
 * `SLEEP_AFTER` in index.ts, in ms: derived from the export, so the tests follow it instead of a copied
 * literal. The `#7765` suite below pins the export's value itself.
 */
const SLEEP_AFTER_MS = (() => {
  const minutes = /^(\d+)m$/u.exec(SLEEP_AFTER)?.[1];
  if (minutes === undefined) throw new Error(`SLEEP_AFTER names minutes: ${SLEEP_AFTER}`);
  return Number(minutes) * MINUTE;
})();
/** The library's alarm comes at least every three minutes while the container runs. */
const ALARM_EVERY_MS = 3 * MINUTE;

interface Line {
  event: string;
  fields: Record<string, unknown>;
}

function recorder(): { lines: Line[]; log: ActivityLog } {
  const lines: Line[] = [];
  return {
    lines,
    log: (event, fields) => {
      lines.push({ event, fields });
    },
  };
}

/** Lets piped bodies and their `then`s settle. */
async function settle(): Promise<void> {
  for (let i = 0; i < 10; i++) await new Promise((resolve) => setImmediate(resolve));
}

describe("activityCause", () => {
  it("names each route's class", () => {
    expect(activityCause("/api/catalog")).toBe("api");
    expect(activityCause("/ws/social")).toBe("ws/social");
    expect(activityCause("/ws/match/abc")).toBe("ws/match");
    expect(activityCause("/ws/watch/abc")).toBe("ws/watch");
    expect(activityCause("/ws/duos")).toBe("ws/duos");
    expect(activityCause(DAILY_SWEEP_PATH)).toBe("cron");
    expect(activityCause(READY_PATH)).toBe("cron");
    expect(activityCause(HEALTH_PATH)).toBe("image-check");
    expect(activityCause(DAILY_NEXT_PATH)).toBe("next-due");
    expect(activityCause(DASHBOARD_SUMMARY_PATH)).toBe("summary");
    expect(activityCause("/elsewhere")).toBe("other");
  });
});

describe("Activity", () => {
  let now = 0;
  const clock = (): number => now;

  beforeEach(() => {
    now = 1_000_000;
  });

  it("names the open one touched last, then the one just closed, then none", () => {
    const activity = new Activity(clock, recorder().log);
    const api = activity.begin("api");
    now += 1;
    const socket = activity.begin("ws/match");
    expect(activity.cause()).toBe("ws/match");
    now += 1;
    activity.touch(api);
    expect(activity.cause()).toBe("api");
    activity.end(api);
    expect(activity.cause()).toBe("ws/match");
    activity.end(socket);
    expect(activity.cause()).toBe("ws/match");
    now += ACTIVITY_JUST_CLOSED_MS + 1;
    expect(activity.cause()).toBe("none");
  });

  it("counts what is open by cause, and a second end does nothing", () => {
    const activity = new Activity(clock, recorder().log);
    const one = activity.begin("api");
    activity.begin("api");
    activity.begin("ws/social");
    activity.end(one);
    activity.end(one);
    expect(activity.size).toBe(2);
    expect(activity.causes()).toEqual({ api: 1, "ws/social": 1 });
  });

  it("logs a renewal at most once a minute per cause", () => {
    const { lines, log } = recorder();
    const activity = new Activity(clock, log);
    const api = activity.begin("api");
    activity.renewed();
    now += ACTIVITY_LOG_EVERY_MS - 1;
    activity.renewed();
    const socket = activity.begin("ws/match");
    activity.renewed();
    now += 1;
    activity.touch(api);
    activity.renewed();
    activity.end(socket);
    expect(lines).toEqual([
      { event: "server.activity.renewed", fields: { cause: "api", open: 1, causes: { api: 1 } } },
      { event: "server.activity.renewed", fields: { cause: "ws/match", open: 2, causes: { api: 1, "ws/match": 1 } } },
      { event: "server.activity.renewed", fields: { cause: "api", open: 2, causes: { api: 1, "ws/match": 1 } } },
    ]);
  });

  it("#8166 counts a person's request waiting on the boot until it settles, and never the sweep's", () => {
    const activity = new Activity(clock, recorder().log);
    now += 1;
    const since = now;
    expect(activity.pending("cron")).toBeUndefined();
    expect(activity.pending("next-due")).toBeUndefined();
    expect(activity.personSince(since)).toBe(false);

    const waiting = activity.pending("api");
    expect(waiting).toBeDefined();
    expect(activity.size).toBe(0);
    now += 10 * ACTIVITY_LOG_EVERY_MS;
    expect(activity.personSince(now)).toBe(true);

    activity.settled(waiting);
    activity.settled(waiting);
    activity.settled(undefined);
    expect(activity.personSince(now + 1)).toBe(false);
    expect(activity.personSince(since)).toBe(true);
  });

  it("#7765 says whether a person was here since a time, open now or since closed", () => {
    const activity = new Activity(clock, recorder().log);
    // The sweep's own cause and the object's own asks never count.
    for (const cause of ["cron", "image-check", "next-due", "other", "none"] as const) {
      const id = activity.begin(cause);
      activity.end(id);
    }
    now += 1;
    const since = now;
    expect(activity.personSince(since)).toBe(false);

    // A request that opened and closed in the window counts.
    const api = activity.begin("api");
    activity.end(api);
    expect(activity.personSince(since)).toBe(true);

    // Past it, nothing counts until the next person.
    now += 1;
    const later = now;
    expect(activity.personSince(later)).toBe(false);

    // A socket held open counts whatever the window, and its traffic renews it.
    const socket = activity.begin("ws/match");
    now += 1_000_000;
    expect(activity.personSince(now)).toBe(true);
    activity.touch(socket);
    const traffic = now;
    activity.end(socket);
    now += 1;
    expect(activity.personSince(traffic)).toBe(true);
    expect(activity.personSince(traffic + 1)).toBe(false);
  });

  it("#8413 an entry opened before since and left open is no arrival, but a later begin, touch, end or wait is", () => {
    const activity = new Activity(clock, recorder().log);
    const socket = activity.begin("ws/match");
    for (const cause of ["cron", "image-check", "next-due"] as const) activity.end(activity.begin(cause));
    now += 10;
    const since = now;
    expect(activity.personSince(since)).toBe(true);
    expect(activity.personArrivedSince(since)).toBe(false);

    activity.touch(socket);
    expect(activity.personArrivedSince(since)).toBe(true);
    now += 10;
    expect(activity.personArrivedSince(now)).toBe(false);

    const waiting = activity.pending("api");
    expect(activity.personArrivedSince(now + 1_000)).toBe(true);
    activity.settled(waiting);
    activity.end(socket);
    expect(activity.personArrivedSince(now)).toBe(true);
    expect(activity.personArrivedSince(now + 1)).toBe(false);
  });

  it("#9892 the refresh cause is no person's visit", () => {
    const activity = new Activity(clock, recorder().log);
    now += 1;
    const since = now;

    const open = activity.begin("refresh");
    expect(activity.personSince(since)).toBe(false);
    activity.touch(open);
    expect(activity.personSince(since)).toBe(false);
    activity.end(open);
    expect(activity.pending("refresh")).toBeUndefined();
    expect(activity.personSince(since)).toBe(false);
    expect(activity.personArrivedSince(since)).toBe(false);

    // Inbound derivation is untouched: a stats path is still a person's `api`.
    expect(activityCause("/api/stats/cards")).toBe("api");
    expect(isPersonCause("refresh")).toBe(false);
    expect(isPersonCause("api")).toBe(true);
  });

  it("#9919 only a refresh, open or just closed, is quiet", () => {
    const activity = new Activity(clock, recorder().log);
    expect(activity.onlyRefresh()).toBe(false);

    for (const other of ["api", "ws/match"] as const) {
      const id = activity.begin(other);
      now += 1;
      const refresh = activity.begin("refresh");
      expect(activity.cause()).toBe("refresh");
      expect(activity.onlyRefresh()).toBe(false);
      activity.end(refresh);
      activity.end(id);
    }

    const refresh = activity.begin("refresh");
    expect(activity.onlyRefresh()).toBe(true);
    const waiting = activity.pending("api");
    expect(activity.onlyRefresh()).toBe(false);
    activity.settled(waiting);
    activity.end(refresh);
    expect(activity.onlyRefresh()).toBe(true);
    now += ACTIVITY_JUST_CLOSED_MS + 1;
    expect(activity.onlyRefresh()).toBe(false);
  });

  it("says at expiry what closed last, how long ago, and what is still open", () => {
    const { lines, log } = recorder();
    const activity = new Activity(clock, log);
    activity.expired();
    activity.end(activity.begin("ws/watch"));
    now += SLEEP_AFTER_MS;
    activity.begin("image-check");
    activity.expired();
    expect(lines).toEqual([
      { event: "server.activity.expired", fields: { last: "none", quietSeconds: null, open: 0, causes: {} } },
      {
        event: "server.activity.expired",
        fields: { last: "ws/watch", quietSeconds: SLEEP_AFTER_MS / 1000, open: 1, causes: { "image-check": 1 } },
      },
    ]);
  });
});

describe("track", () => {
  it("holds a body open until it is read to the end", async () => {
    const activity = new Activity(Date.now, recorder().log);
    const answer = track(activity, activity.begin("api"), null, new Response("body"), FAKE_SOCKETS);
    await settle();
    expect(activity.size).toBe(1);
    expect(await answer.text()).toBe("body");
    await settle();
    expect(activity.size).toBe(0);
  });

  it("gives a cancelled body back", async () => {
    const activity = new Activity(Date.now, recorder().log);
    const answer = track(activity, activity.begin("api"), null, new Response("body"), FAKE_SOCKETS);
    await answer.body?.cancel();
    await settle();
    expect(activity.size).toBe(0);
  });

  it("gives an aborted request's count back, before or after the answer", async () => {
    const activity = new Activity(Date.now, recorder().log);
    const before = new AbortController();
    before.abort();
    track(activity, activity.begin("api"), before.signal, new Response("unread"), FAKE_SOCKETS);
    expect(activity.size).toBe(0);
    const after = new AbortController();
    track(activity, activity.begin("api"), after.signal, new Response("unread"), FAKE_SOCKETS);
    expect(activity.size).toBe(1);
    after.abort();
    expect(activity.size).toBe(0);
  });

  /** A body of `pieces`, saying whether it was cancelled. */
  function pieces(count: number): { body: ReadableStream<Uint8Array>; cancelled: () => boolean } {
    let left = count;
    let cancelled = false;
    const body = new ReadableStream<Uint8Array>({
      pull(controller) {
        if (left-- > 0) controller.enqueue(new Uint8Array([left]));
        else controller.close();
      },
      cancel() {
        cancelled = true;
      },
    });
    return { body, cancelled: () => cancelled };
  }

  it("#10000 cancels an answer nobody reads for ANSWER_STALL_MS, at its start or part way", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      for (const read of [0, 1]) {
        const activity = new Activity(Date.now, recorder().log);
        const { body, cancelled } = pieces(3);
        const answer = track(activity, activity.begin("api"), null, new Response(body), FAKE_SOCKETS);
        const reader = answer.body?.getReader();
        for (let i = 0; i < read; i++) expect((await reader?.read())?.done).toBe(false);

        vi.advanceTimersByTime(ANSWER_STALL_MS - 1);
        await settle();
        expect([activity.size, cancelled()]).toEqual([1, false]);
        vi.advanceTimersByTime(1);
        await settle();
        expect([activity.size, cancelled()]).toEqual([0, true]);
        await expect(reader?.read()).rejects.toThrow("left unread");
      }
    } finally {
      vi.useRealTimers();
    }
  });

  it("#10000 starts the wait over with each piece, and never waits on a slow server", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      const activity = new Activity(Date.now, recorder().log);
      const { readable, writable } = new TransformStream<Uint8Array, Uint8Array>();
      const server = writable.getWriter();
      const answer = track(activity, activity.begin("api"), null, new Response(readable), FAKE_SOCKETS);
      const reader = answer.body?.getReader();
      for (let i = 0; i < 3; i++) {
        vi.advanceTimersByTime(ANSWER_STALL_MS - 1);
        const asked = reader?.read();
        await settle();
        vi.advanceTimersByTime(ANSWER_STALL_MS * 2);
        void server.write(new Uint8Array([i]));
        expect(await asked).toEqual({ done: false, value: new Uint8Array([i]) });
      }
      void server.close();
      expect((await reader?.read())?.done).toBe(true);
      expect(activity.size).toBe(0);
      expect(vi.getTimerCount()).toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("#10000 cancels the server's answer when its client aborts, before or after it came", async () => {
    for (const early of [true, false]) {
      const activity = new Activity(Date.now, recorder().log);
      const client = new AbortController();
      const { body, cancelled } = pieces(3);
      if (early) client.abort();
      track(activity, activity.begin("api"), client.signal, new Response(body), FAKE_SOCKETS);
      client.abort();
      await settle();
      expect([activity.size, cancelled()]).toEqual([0, true]);
    }
  });

  it("#10000 hands on a failure of the server's answer, and counts it over", async () => {
    const activity = new Activity(Date.now, recorder().log);
    const body = new ReadableStream<Uint8Array>({
      pull() {
        throw new Error("server went away");
      },
    });
    const answer = track(activity, activity.begin("api"), null, new Response(body), FAKE_SOCKETS);
    await expect(answer.text()).rejects.toThrow("server went away");
    expect(activity.size).toBe(0);
  });

  it("ends an answer with no body at once, and hands it on as it is", () => {
    const activity = new Activity(Date.now, recorder().log);
    const empty = new Response(null, { status: 204 });
    expect(track(activity, activity.begin("api"), null, empty, FAKE_SOCKETS)).toBe(empty);
    expect(activity.size).toBe(0);
  });

  it("relays a socket both ways, touching it on each frame, until either side closes", () => {
    const { lines, log } = recorder();
    let now = 0;
    const activity = new Activity(() => now, log);
    const [inner, library] = fakePair();
    const socket = activity.begin("ws/match");
    activity.begin("api");
    now += 1;
    const answer = track(activity, socket, null, socketAnswer(inner), FAKE_SOCKETS);
    const player = (answer as unknown as { webSocket: FakeSocket }).webSocket;
    expect(answer.status).toBe(101);
    player.send("move");
    expect(library.received).toEqual(["move"]);
    activity.renewed();
    library.send("view");
    expect(player.received).toEqual(["view"]);
    expect(activity.size).toBe(2);
    player.close(1006, "gone");
    expect(activity.size).toBe(1);
    expect(library.closed).toBe(true);
    expect(lines[0]?.fields["cause"]).toBe("ws/match");
  });

  it("gives a socket back when the server's side closes first", () => {
    const activity = new Activity(Date.now, recorder().log);
    const [inner, library] = fakePair();
    const answer = track(activity, activity.begin("ws/social"), null, socketAnswer(inner), FAKE_SOCKETS);
    library.close(1000, "bye");
    expect(activity.size).toBe(0);
    expect((answer as unknown as { webSocket: FakeSocket }).webSocket.closed).toBe(true);
  });
});

/** A `Server` over the fake library, asleep, with storage in memory. */
async function sleepingServer(): Promise<{
  server: Server;
  library: FakeContainer;
  ctx: { container: { running: boolean } };
  entries: Map<string, unknown>;
}> {
  const settings = { DEPLOYED_COMMIT: "abc123" };
  const entries = new Map<string, unknown>([["jackioh:server.settings:fingerprint", await settingsFingerprint(settings)]]);
  const storage = {
    get: (key: string) => Promise.resolve(entries.get(key)),
    put: (key: string, value: unknown) => {
      entries.set(key, value);
      return Promise.resolve();
    },
    delete: (key: string) => Promise.resolve(entries.delete(key)),
  };
  const ctx = { container: { running: false }, storage, waitUntil: vi.fn() };
  const server = new Server(
    ctx as unknown as ConstructorParameters<typeof Server>[0],
    settings as unknown as ConstructorParameters<typeof Server>[1],
  );
  (server as unknown as { sockets: typeof FAKE_SOCKETS }).sockets = FAKE_SOCKETS;
  const library = server as unknown as FakeContainer;
  library.answer = (request) =>
    Promise.resolve(
      new URL(request.url).pathname === DAILY_NEXT_PATH ? Response.json({ nextDueAt: null }) : new Response("ok"),
    );
  return { server, library, ctx, entries };
}

/** Runs the library's alarms over `ms`, as it schedules them while the container runs. */
async function waitFor(library: FakeContainer, ms: number): Promise<void> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    vi.setSystemTime(Math.min(until, Date.now() + ALARM_EVERY_MS, Math.max(library.sleepAfterMs, Date.now() + 1)));
    await library.alarm();
    await settle();
  }
}

describe("the container sleeps SLEEP_AFTER after the last client request", () => {
  let log: MockInstance<typeof console.log>;

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-08T12:00:00Z"));
    log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  function events(name: string): Record<string, unknown>[] {
    return log.mock.calls.filter((call) => call[0] === name).map((call) => call[1] as Record<string, unknown>);
  }

  it("after an api request whose answer was read", async () => {
    const { server, library, ctx } = await sleepingServer();
    const answer = await server.fetch(new Request("https://jackioh.com/api/catalog"));
    expect(await answer.text()).toBe("ok");
    await settle();
    const lastRequest = Date.now();

    await waitFor(library, SLEEP_AFTER_MS - 1);
    expect(ctx.container.running).toBe(true);
    await waitFor(library, 1);
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([lastRequest + SLEEP_AFTER_MS]);
    expect(events("server.activity.renewed").map((fields) => fields["cause"])).toEqual(
      expect.arrayContaining(["api", "next-due"]),
    );
    expect(events("server.activity.expired")).toEqual([{ last: "api", quietSeconds: SLEEP_AFTER_MS / 1000, open: 0, causes: {} }]);
  });

  it("#10000 after an answer its client left unread, once the wait for a reader is over", async () => {
    const { server, library, ctx } = await sleepingServer();
    vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
    vi.setSystemTime(new Date("2026-12-08T12:00:00Z"));
    // Held, never read nor cancelled, and no abort says so: what the object sees of some clients that hang up.
    const abandoned = await server.fetch(new Request("https://jackioh.com/api/stats/cards"));
    await settle();
    expect(library.inflightRequests).toBe(1);

    await vi.advanceTimersByTimeAsync(ANSWER_STALL_MS);
    await settle();
    expect(library.inflightRequests).toBe(0);
    const given = Date.now();
    await waitFor(library, SLEEP_AFTER_MS);
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([given + SLEEP_AFTER_MS]);
    expect(abandoned.status).toBe(200);
  });

  it("#6076 after the object's own asks, each left unread: the image check, the hourly sweep and a refresh", async () => {
    const { server, library, ctx } = await sleepingServer();
    // A deploy restarted the object over a running container, so its first ask checks the image.
    ctx.container.running = true;
    library.answer = (request) => {
      const { pathname } = new URL(request.url);
      if (pathname === DAILY_NEXT_PATH) return Promise.resolve(Response.json({ nextDueAt: null }));
      return Promise.resolve(new Response("ok", { headers: { "x-deployed-commit": "abc123" } }));
    };

    expect(await server.sweepDaily()).toBe(200);
    // #9892: the stale-stats refresh carries the Worker's own cause, never a person's visit.
    await server.fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"), "refresh");
    await settle();
    expect(library.inflightRequests).toBe(0);
    expect((server as unknown as { activity: Activity }).activity.size).toBe(0);
    const asked = Date.now();

    await waitFor(library, SLEEP_AFTER_MS - 1);
    expect(ctx.container.running).toBe(true);
    await waitFor(library, 1);
    expect(library.stops).toEqual([asked + SLEEP_AFTER_MS]);
    const renewed = events("server.activity.renewed").map((fields) => fields["cause"]);
    expect(renewed).toEqual(expect.arrayContaining(["image-check", "cron", "next-due"]));
    // #9919: the refresh leaves the idle deadline alone, so it logs no renewal.
    expect(renewed).not.toContain("refresh");
    expect(events("server.activity.expired")).toEqual([{ last: "refresh", quietSeconds: SLEEP_AFTER_MS / 1000, open: 0, causes: {} }]);
  });

  /** A warm server whose refreshes are held until `release`, and whose `/ws/*` answers a socket. */
  async function refreshingServer(): Promise<
    Awaited<ReturnType<typeof sleepingServer>> & {
      /** The container's own side: what it sends is a frame from the container. */
      serverSide: FakeSocket;
      refresh: () => Promise<Response | undefined>;
      release: () => void;
    }
  > {
    const warm = await sleepingServer();
    const [containerEnd, serverSide] = fakePair();
    let release!: () => void;
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    warm.library.answer = async (request) => {
      const { pathname } = new URL(request.url);
      if (pathname === DAILY_NEXT_PATH) return Response.json({ nextDueAt: null });
      if (pathname.startsWith("/ws/")) return socketAnswer(containerEnd);
      if (pathname.startsWith("/api/stats/")) await held;
      return new Response("ok");
    };
    const refresh = (): Promise<Response | undefined> =>
      warm.server.fetchIfAwake(new Request("https://jackioh.com/api/stats/cards"), "refresh");
    return { ...warm, serverSide, refresh, release };
  }

  async function visit(server: Server): Promise<Response> {
    return server.fetch(new Request("https://jackioh.com/api/catalog"));
  }

  function later(ms: number): void {
    vi.setSystemTime(Date.now() + ms);
  }

  it("#9919 refreshes leave the idle deadline where it was", async () => {
    const { server, library, ctx, refresh, release } = await refreshingServer();
    release();
    await (await visit(server)).text();
    await settle();
    const visited = Date.now();

    for (let i = 0; i < 3; i++) {
      later(SLEEP_AFTER_MS / 4);
      expect(await (await refresh())?.text()).toBe("ok");
      await settle();
      expect(library.sleepAfterMs).toBe(visited + SLEEP_AFTER_MS);
    }

    await waitFor(library, visited + SLEEP_AFTER_MS - Date.now());
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([visited + SLEEP_AFTER_MS]);
    expect(events("server.activity.renewed").map((fields) => fields["cause"])).not.toContain("refresh");
  });

  it("#9919 a person who finishes during a refresh keeps the whole SLEEP_AFTER", async () => {
    const { server, library, refresh, release } = await refreshingServer();
    await (await visit(server)).text();
    await settle();
    const refreshing = refresh();
    await settle();
    const answer = await visit(server);
    later(SLEEP_AFTER_MS / 4);
    await answer.text();
    await settle();
    const visited = Date.now();

    later(SLEEP_AFTER_MS / 4);
    release();
    await refreshing;
    await settle();
    await waitFor(library, visited + SLEEP_AFTER_MS - Date.now());
    expect(library.stops).toEqual([visited + SLEEP_AFTER_MS]);
  });

  it("#9919 a socket that closes during a refresh keeps the whole SLEEP_AFTER", async () => {
    const { server, library, refresh, release } = await refreshingServer();
    const answer = await server.fetch(new Request("https://jackioh.com/ws/match/abc"));
    const player = (answer as unknown as { webSocket: FakeSocket }).webSocket;
    const refreshing = refresh();
    await settle();
    later(SLEEP_AFTER_MS / 4);
    player.close(1000, "done");
    const closedAt = Date.now();

    later(SLEEP_AFTER_MS / 4);
    release();
    await refreshing;
    await settle();
    await waitFor(library, closedAt + SLEEP_AFTER_MS - Date.now());
    expect(library.stops).toEqual([closedAt + SLEEP_AFTER_MS]);
  });

  it("#9919 a socket's frame renews while a refresh is open", async () => {
    const { server, library, serverSide, refresh, release } = await refreshingServer();
    await server.fetch(new Request("https://jackioh.com/ws/match/abc"));
    later(1);
    const refreshing = refresh();
    await settle();
    later(SLEEP_AFTER_MS / 4);
    serverSide.send("view");
    expect(library.sleepAfterMs).toBe(Date.now() + SLEEP_AFTER_MS);
    release();
    await refreshing;
  });

  it("#9919 a refresh in flight when the deadline runs out is not cut off", async () => {
    const { server, library, ctx, refresh, release } = await refreshingServer();
    await (await visit(server)).text();
    await settle();
    const refreshing = refresh();
    await settle();

    await waitFor(library, SLEEP_AFTER_MS);
    const alarmed = Date.now();
    expect(ctx.container.running).toBe(true);
    expect(library.sleepAfterMs).toBe(alarmed + SLEEP_AFTER_MS);

    later(SLEEP_AFTER_MS / 4);
    release();
    expect(await (await refreshing)?.text()).toBe("ok");
    await settle();
    expect(library.sleepAfterMs).toBe(alarmed + SLEEP_AFTER_MS);
    await waitFor(library, alarmed + SLEEP_AFTER_MS - Date.now());
    expect(library.stops).toEqual([alarmed + SLEEP_AFTER_MS]);
  });

  it("after a socket closes, and not while it is open", async () => {
    const { server, library, ctx } = await sleepingServer();
    const [containerEnd, serverSide] = fakePair();
    library.answer = (request) =>
      Promise.resolve(new URL(request.url).pathname === DAILY_NEXT_PATH ? Response.json({ nextDueAt: null }) : socketAnswer(containerEnd));
    const answer = await server.fetch(new Request("https://jackioh.com/ws/match/abc"));
    const player = (answer as unknown as { webSocket: FakeSocket }).webSocket;
    player.send("hello");
    expect(serverSide.received).toEqual(["hello"]);

    await waitFor(library, 4 * SLEEP_AFTER_MS);
    expect(ctx.container.running).toBe(true);
    expect(events("server.activity.renewed").at(-1)).toEqual({ cause: "ws/match", open: 1, causes: { "ws/match": 1 } });

    player.close(1000, "done");
    const closedAt = Date.now();
    await waitFor(library, SLEEP_AFTER_MS);
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([closedAt + SLEEP_AFTER_MS]);
    expect(serverSide.closed).toBe(true);
  });

  it("after a request whose client hung up mid-boot", async () => {
    const { server, library, ctx } = await sleepingServer();
    let boot!: () => void;
    library.booting = new Promise((resolve) => {
      boot = resolve;
    });
    library.answer = (request) =>
      request.signal.aborted ? Promise.reject(new Error("The operation was aborted")) : Promise.resolve(new Response("ok"));
    const client = new AbortController();
    const pending = server.fetch(new Request("https://jackioh.com/api/catalog", { signal: client.signal }));
    await settle();
    client.abort();
    boot();
    library.booting = undefined;
    const answer = await pending;
    expect(answer.status).toBe(500);
    await settle();
    expect(library.inflightRequests).toBe(0);
    expect((server as unknown as { activity: Activity }).activity.size).toBe(0);
    const hungUp = Date.now();

    library.answer = () => Promise.resolve(Response.json({ nextDueAt: null }));
    await waitFor(library, SLEEP_AFTER_MS);
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([hungUp + SLEEP_AFTER_MS]);
  });
});

describe("#7765 a wake only the sweep caused stops once it answers", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-08T12:00:00Z"));
    vi.spyOn(console, "log").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("pins SLEEP_AFTER to two minutes", () => {
    expect(SLEEP_AFTER).toBe("2m");
    expect(SLEEP_AFTER_MS).toBe(2 * MINUTE);
  });

  it("stops right after the sweep and keeps the next due time, without waiting out SLEEP_AFTER", async () => {
    const { server, library, ctx, entries } = await sleepingServer();
    const due = Date.now() + 3_600_000;
    library.answer = (request) =>
      Promise.resolve(
        new URL(request.url).pathname === DAILY_NEXT_PATH
          ? Response.json({ nextDueAt: due })
          : new Response("swept", { status: 200 }),
      );

    const swept = Date.now();
    expect(await server.sweepDaily()).toBe(200);
    await settle();

    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([swept]);
    expect(entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: due });
    await waitFor(library, SLEEP_AFTER_MS);
    expect(library.stops).toHaveLength(1);
  });

  it("a wake that also served a request stays up for SLEEP_AFTER after the sweep", async () => {
    const { server, library, ctx } = await sleepingServer();
    const answer = await server.fetch(new Request("https://jackioh.com/api/catalog"));
    expect(await answer.text()).toBe("ok");
    await settle();
    expect(await server.sweepDaily()).toBe(200);
    await settle();
    const swept = Date.now();

    await waitFor(library, SLEEP_AFTER_MS - 1);
    expect(ctx.container.running).toBe(true);
    await waitFor(library, 1);
    expect(ctx.container.running).toBe(false);
    expect(library.stops).toEqual([swept + SLEEP_AFTER_MS]);
  });

  /** A server whose boot is held; the second caller's own start resolves later. */
  async function bootingServer(): Promise<{
    server: Server;
    library: FakeContainer;
    ctx: { container: { running: boolean } };
    boot: () => void;
    letPersonThrough: () => void;
    /** Resolves when the nth `startAndWaitForPorts` call (from 1) has begun waiting on the boot. */
    started: (nth: number) => Promise<void>;
  }> {
    const { server, library, ctx } = await sleepingServer();
    let boot!: () => void;
    const booting = new Promise<void>((resolve) => {
      boot = resolve;
    });
    library.booting = booting;
    let booted = false;
    void booting.then(() => {
      booted = true;
    });
    library.getState = () => Promise.resolve({ status: ctx.container.running && booted ? "healthy" : "starting" });
    let letPersonThrough!: () => void;
    const person = new Promise<void>((resolve) => {
      letPersonThrough = resolve;
    });
    const start = library.startAndWaitForPorts.bind(library);
    const begun: (() => void)[] = [];
    const began = [new Promise<void>((resolve) => begun.push(resolve)), new Promise<void>((resolve) => begun.push(resolve))];
    let starts = 0;
    library.startAndWaitForPorts = async (options) => {
      const call = ++starts;
      begun[call - 1]?.();
      await start(options);
      if (call > 1) await person;
    };
    return { server, library, ctx, boot, letPersonThrough, started: (nth) => began[nth - 1] ?? Promise.resolve() };
  }

  it("#8166 a person arriving while the sweep boots the container keeps it up", async () => {
    const { server, library, ctx, boot, letPersonThrough, started } = await bootingServer();
    const sweeping = server.sweepDaily();
    await started(1);
    const answering = server.fetch(new Request("https://jackioh.com/api/catalog"));
    await started(2);

    boot();
    expect(await sweeping).toBe(200);
    expect(library.stops).toEqual([]);
    expect(ctx.container.running).toBe(true);

    letPersonThrough();
    expect(await (await answering).text()).toBe("ok");
    await settle();
    expect(library.stops).toEqual([]);
    expect(ctx.container.running).toBe(true);
    const served = Date.now();

    await waitFor(library, SLEEP_AFTER_MS - 1);
    expect(ctx.container.running).toBe(true);
    await waitFor(library, 1);
    expect(library.stops).toEqual([served + SLEEP_AFTER_MS]);
  });

  it("#8166 a person who hung up mid-boot no longer holds the container up", async () => {
    const { server, library, ctx, boot, letPersonThrough, started } = await bootingServer();
    library.answer = (request) =>
      request.signal.aborted ? Promise.reject(new Error("The operation was aborted")) : Promise.resolve(new Response("ok"));
    const sweeping = server.sweepDaily();
    await started(1);
    const client = new AbortController();
    const answering = server.fetch(new Request("https://jackioh.com/api/catalog", { signal: client.signal }));
    await started(2);
    client.abort();
    boot();
    letPersonThrough();
    expect(await sweeping).toBe(200);
    expect((await answering).status).toBe(500);
    await settle();

    const activity = (server as unknown as { activity: Activity }).activity;
    expect(activity.personSince(Date.now() + 1)).toBe(false);
    expect(activity.size).toBe(0);
    await waitFor(library, SLEEP_AFTER_MS);
    expect(ctx.container.running).toBe(false);
  });
});
