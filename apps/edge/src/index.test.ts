// The container library and the runtime's entrypoint class are replaced: their real ones need Cloudflare's runtime.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { API_REQUEST_TIMEOUT_SECONDS } from "../../web/src/wire/serverConfig.ts";
import { ALERT_WINDOW_MS } from "./alertConstants.ts";
import worker, {
  Admin,
  Dashboard,
  DAILY_NEXT_DUE_KEY,
  DAILY_NEXT_TIMEOUT_MS,
  IMAGE_CHECK_RETRY_MS,
  IMAGE_CHECK_TIMEOUT_MS,
  SETTINGS_FINGERPRINT_KEY,
  Server,
  START_WAIT_MS,
  SUMMARY_KEY,
  TOLD_AT_KEY,
  ROLLOUT_AT_KEY,
  ROLLOUT_GRACE_MS,
  WAKES_KEY,
  type Env,
} from "./index.ts";
import { watched } from "./container.fake.ts";
import { FakeNetwork } from "./network.fake.ts";
import {
  ADMIN_PREFIX,
  AWAKE_PATH,
  DAILY_NEXT_PATH,
  DAILY_SWEEP_CRON,
  DAILY_SWEEP_PATH,
  DASHBOARD_SUMMARY_PATH,
  HEALTH_PATH,
  READY_PATH,
  SECURITY_HEADERS,
  SERVER_PORT,
  STATS_LOAD_STEPS,
  WAKES_KEPT,
  settingsFingerprint,
  wakesOf,
  type AwakeReport,
  type Wake,
} from "./routing.ts";
import { ROBLOX_PROFILE_PATH } from "./roblox.ts";
import { COUNTRY_PATH } from "../../web/src/net/countryPath.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

const library = vi.hoisted(() => ({
  fetch: vi.fn<(request: Request) => Promise<Response>>(),
  getState: vi.fn<() => Promise<{ status: string }>>(),
  startAndWaitForPorts: vi.fn<(options: unknown) => Promise<void>>(),
  containerFetch: vi.fn<(...args: unknown[]) => Promise<Response>>(),
  stop: vi.fn<(...args: unknown[]) => Promise<void>>(),
  renewActivityTimeout: vi.fn<() => void>(),
  destroy: vi.fn<() => Promise<void>>(),
  onActivityExpired: vi.fn<() => Promise<void>>(),
  onError: vi.fn<(error: unknown) => unknown>(),
}));

vi.mock("@cloudflare/containers", () => ({
  Container: class {
    constructor(
      protected ctx: unknown,
      protected env: unknown,
    ) {}

    // Methods, not fields: a field would shadow the `Server` method under test.
    fetch(request: Request): Promise<Response> {
      return library.fetch(request);
    }
    getState(): Promise<{ status: string }> {
      return library.getState();
    }
    startAndWaitForPorts(options: unknown): Promise<void> {
      return library.startAndWaitForPorts(options);
    }
    containerFetch(...args: unknown[]): Promise<Response> {
      return library.containerFetch(...args);
    }
    stop(...args: unknown[]): Promise<void> {
      return library.stop(...args);
    }
    renewActivityTimeout(): void {
      library.renewActivityTimeout();
    }
    destroy(): Promise<void> {
      return library.destroy();
    }
    onActivityExpired(): Promise<void> {
      return library.onActivityExpired();
    }
    onError(error: unknown): unknown {
      return library.onError(error);
    }
  },
}));

vi.mock("cloudflare:workers", () => ({
  WorkerEntrypoint: class {
    constructor(
      protected ctx: unknown,
      protected env: unknown,
    ) {}
  },
}));

const COMMIT = "abc123";
const LISTENING = new Response("from the server");
/** For a test not about what a request leaves running. */
const REQUEST_CTX = { waitUntil: vi.fn(), passThroughOnException: vi.fn() } as unknown as ExecutionContext;
/** For a test not about what a cron run tells people. */
const CRON_CTX = { waitUntil: vi.fn() } as unknown as ExecutionContext;
/** #4118: the commit and nothing else. */
const SETTINGS = { DEPLOYED_COMMIT: COMMIT };
/** #4118: the settings after a secret changed. */
const CHANGED = { DEPLOYED_COMMIT: COMMIT, DEV_PROFILE_IDS: "profile-1" };
/** #4118: a secret the logs must never carry. */
const SECRET = "postgresql://postgres:hunter2@db.example.com/postgres";
const FINGERPRINT = await settingsFingerprint(SETTINGS);

/** #4118: storage over a Map two objects can share (a restart); holds `SETTINGS`' fingerprint by default. */
function memoryStorage(entries = new Map<string, unknown>([[SETTINGS_FINGERPRINT_KEY, FINGERPRINT]])) {
  return {
    entries,
    get: vi.fn((key: string) => Promise.resolve(entries.get(key))),
    put: vi.fn((key: string, value: unknown) => {
      entries.set(key, value);
      return Promise.resolve();
    }),
    delete: vi.fn((key: string) => Promise.resolve(entries.delete(key))),
  };
}

/** #4118: every argument a `console.warn` spy got, as text. */
function logged(warn: { mock: { calls: unknown[][] } }): string {
  return JSON.stringify(warn.mock.calls.flat().map(String));
}

function serverWith(running: boolean, storage = memoryStorage()): Server {
  const ctx = { container: { running }, waitUntil: vi.fn(), storage };
  return new Server(
    ctx as unknown as ConstructorParameters<typeof Server>[0],
    SETTINGS as unknown as ConstructorParameters<typeof Server>[1],
  );
}

/** `ctx` and `env` set by hand; storage defaults to holding `SETTINGS`' fingerprint. */
function serverWithCtx(ctx: unknown, env: unknown): Server {
  return new Server(
    { storage: memoryStorage(), ...(ctx as Record<string, unknown>) } as unknown as ConstructorParameters<typeof Server>[0],
    env as unknown as ConstructorParameters<typeof Server>[1],
  );
}

function resetLibrary(): void {
  vi.clearAllMocks();
  library.fetch.mockResolvedValue(LISTENING);
  library.getState.mockResolvedValue({ status: "healthy" });
  library.startAndWaitForPorts.mockResolvedValue();
  library.stop.mockResolvedValue();
  library.destroy.mockResolvedValue();
  library.onActivityExpired.mockResolvedValue();
  library.onError.mockImplementation((error: unknown) => {
    throw error;
  });
  library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": COMMIT } }));
}

function request(): Request {
  return new Request("https://jackioh.com/api/catalog");
}

describe("a request and a sleeping server", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    library.fetch.mockResolvedValue(LISTENING);
    library.getState.mockResolvedValue({ status: "healthy" });
    library.startAndWaitForPorts.mockResolvedValue();
    library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": COMMIT } }));
  });

  it("waits START_WAIT_MS for it to listen, then reaches it", async () => {
    const answer = await serverWith(false).fetch(request());

    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
    expect(library.startAndWaitForPorts).toHaveBeenCalledWith({
      ports: SERVER_PORT,
      cancellationOptions: expect.objectContaining({ portReadyTimeoutMS: START_WAIT_MS }) as unknown,
    });
    expect(library.fetch.mock.invocationCallOrder[0]).toBeGreaterThan(
      library.startAndWaitForPorts.mock.invocationCallOrder[0]!,
    );
    expect(answer).toBe(LISTENING);
  });

  it("waits the same for a server already booting, the second caller of a wake", async () => {
    library.getState.mockResolvedValue({ status: "running" });

    await serverWith(true).fetch(request());

    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
  });

  it("does not wait for a healthy server", async () => {
    await serverWith(true).fetch(request());

    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.fetch).toHaveBeenCalledOnce();
  });

  it("leaves a server that never listens to the library's own answer", async () => {
    const refused = new Response("Failed to start container", { status: 500 });
    library.startAndWaitForPorts.mockRejectedValue(new Error("not listening"));
    library.fetch.mockResolvedValue(refused);
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);

    expect(await serverWith(false).fetch(request())).toBe(refused);
    expect(warn).toHaveBeenCalledWith("server.start_failed", expect.any(Error));
  });

  it("answers before the client gives up on the request", () => {
    expect(START_WAIT_MS).toBeLessThan(API_REQUEST_TIMEOUT_SECONDS * 1000);
  });
});

describe("the image check on the first request", () => {
  beforeEach(() => {
    resetLibrary();
  });

  it("asks the running server for its commit at /healthz on the server's port", async () => {
    await serverWith(true).fetch(request());

    expect(library.containerFetch).toHaveBeenCalledOnce();
    expect(library.containerFetch).toHaveBeenCalledWith("http://container/healthz", { signal: expect.any(AbortSignal) as unknown }, SERVER_PORT);
  });

  it("leaves a server that is not running unchecked", async () => {
    await serverWith(false).fetch(request());

    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.fetch).toHaveBeenCalledOnce();
  });

  it("leaves a server on the deployed commit running", async () => {
    const storage = memoryStorage();

    await serverWith(true, storage).fetch(request());

    expect(library.stop).not.toHaveBeenCalled();
    expect(library.destroy).not.toHaveBeenCalled();
    // Its settings are the ones it started with, so there is nothing to remember.
    expect(storage.put).not.toHaveBeenCalled();
  });

  it("starts a server whose context names no container", async () => {
    const answer = await serverWithCtx({}, { DEPLOYED_COMMIT: COMMIT }).fetch(request());

    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
    expect(answer).toBe(LISTENING);
  });

  it("reports a server it cannot ask, and still reaches it", async () => {
    library.containerFetch.mockRejectedValue(new Error("no answer"));
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);

    expect(await serverWith(true).fetch(request())).toBe(LISTENING);
    expect(warn).toHaveBeenCalledWith("server.image_check_failed", expect.any(Error));
    expect(library.stop).not.toHaveBeenCalled();
  });

  it("stops a server on an older image with SIGTERM, and leaves it once it stops", async () => {
    const container = { running: true };
    library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": "older" } }));
    library.stop.mockImplementation(() => {
      container.running = false;
      return Promise.resolve();
    });

    await serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT }).fetch(request());

    expect(library.stop).toHaveBeenCalledWith("SIGTERM");
    expect(library.destroy).not.toHaveBeenCalled();
  });

  it("waits out a server on an older image that stays up, then destroys it", async () => {
    vi.useFakeTimers();
    try {
      resetLibrary();
      library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": "older" } }));

      const fetching = serverWithCtx({ container: { running: true } }, { DEPLOYED_COMMIT: COMMIT }).fetch(request());
      // Still draining: the destroy has to wait for the full wait, not a skipped or shortened one.
      await vi.advanceTimersByTimeAsync(29_000);
      expect(library.stop).toHaveBeenCalledWith("SIGTERM");
      expect(library.destroy).not.toHaveBeenCalled();
      // Past the wait: the server is still up, so it is destroyed.
      await vi.advanceTimersByTimeAsync(1_000);
      expect(library.destroy).toHaveBeenCalledOnce();
      await fetching;
    } finally {
      vi.useRealTimers();
    }
  });

  describe("a check that did not settle, or one that did", () => {
    const OLDER = () => new Response(null, { headers: { "x-deployed-commit": "older" } });

    it("asks again after the retry interval when the check failed, and retires an older commit then", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        vi.spyOn(console, "warn").mockImplementation(() => undefined);
        const container = { running: true };
        library.containerFetch.mockRejectedValueOnce(new Error("no answer")).mockResolvedValue(OLDER());
        library.stop.mockImplementation(() => {
          container.running = false;
          return Promise.resolve();
        });
        const server = serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT });

        expect(await server.fetch(request())).toBe(LISTENING);
        expect(library.containerFetch).toHaveBeenCalledOnce();
        expect(library.stop).not.toHaveBeenCalled();

        // Inside the interval the request goes through without a new check.
        expect(await server.fetch(request())).toBe(LISTENING);
        expect(library.containerFetch).toHaveBeenCalledOnce();

        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS);
        expect(await server.fetch(request())).toBe(LISTENING);
        expect(library.containerFetch).toHaveBeenCalledTimes(2);
        expect(library.stop).toHaveBeenCalledWith("SIGTERM");
      } finally {
        vi.useRealTimers();
      }
    });

    it("leaves that request and the next one answered when stop rejects once", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
        const container = { running: true };
        library.containerFetch.mockImplementation(() => Promise.resolve(OLDER()));
        library.stop.mockRejectedValueOnce(new Error("refused")).mockImplementation(() => {
          container.running = false;
          return Promise.resolve();
        });
        const server = serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT });

        expect(await server.fetch(request())).toBe(LISTENING);
        expect(warn).toHaveBeenCalledWith("server.retire_failed", expect.any(Error));
        expect(library.destroy).not.toHaveBeenCalled();

        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS);
        expect(await server.fetch(request())).toBe(LISTENING);
        expect(library.stop).toHaveBeenCalledTimes(2);
      } finally {
        vi.useRealTimers();
      }
    });

    it("logs a destroy that rejects and still answers", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
        library.containerFetch.mockResolvedValue(OLDER());
        library.destroy.mockRejectedValueOnce(new Error("refused"));

        const fetching = serverWithCtx({ container: { running: true } }, { DEPLOYED_COMMIT: COMMIT }).fetch(request());
        await vi.advanceTimersByTimeAsync(30_000);

        expect(await fetching).toBe(LISTENING);
        expect(warn).toHaveBeenCalledWith("server.retire_failed", expect.any(Error));
      } finally {
        vi.useRealTimers();
      }
    });

    it("lets the request through when /healthz never answers, once the timeout passes", async () => {
      // A native `AbortSignal.timeout` is not driven by fake timers, so the test holds the signal.
      const controller = new AbortController();
      const timeout = vi.spyOn(AbortSignal, "timeout").mockReturnValue(controller.signal);
      try {
        resetLibrary();
        const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
        library.containerFetch.mockImplementation(
          (_url, init) =>
            new Promise<Response>((resolve) => {
              // The library's `containerFetch` answers an aborted fetch with a 500 instead of rejecting.
              (init as RequestInit).signal?.addEventListener("abort", () =>
                resolve(new Response("Error proxying request to container: timed out", { status: 500 })),
              );
            }),
        );

        let settled = false;
        const fetching = serverWith(true)
          .fetch(request())
          .finally(() => {
            settled = true;
          });
        await Promise.resolve();
        expect(timeout).toHaveBeenCalledWith(IMAGE_CHECK_TIMEOUT_MS);
        expect(settled).toBe(false);

        controller.abort();
        expect(await fetching).toBe(LISTENING);
        expect(warn).toHaveBeenCalledWith("server.image_check_failed", 500);
        expect(library.stop).not.toHaveBeenCalled();
      } finally {
        timeout.mockRestore();
      }
    });

    it("takes the library's 500 for a failed check, not an older image, and asks again after the interval", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
        const container = { running: true };
        library.containerFetch
          .mockResolvedValueOnce(new Response("Error proxying request to container: timed out", { status: 500 }))
          .mockResolvedValue(OLDER());
        library.stop.mockImplementation(() => {
          container.running = false;
          return Promise.resolve();
        });
        const server = serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT });

        expect(await server.fetch(request())).toBe(LISTENING);
        expect(warn).toHaveBeenCalledWith("server.image_check_failed", 500);
        expect(library.stop).not.toHaveBeenCalled();

        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS);
        expect(await server.fetch(request())).toBe(LISTENING);
        expect(library.containerFetch).toHaveBeenCalledTimes(2);
        expect(library.stop).toHaveBeenCalledWith("SIGTERM");
      } finally {
        vi.useRealTimers();
      }
    });

    it("does not repeat a check that succeeded", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const server = serverWith(true);

        await server.fetch(request());
        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS * 3);
        await server.fetch(request());

        expect(library.containerFetch).toHaveBeenCalledOnce();
      } finally {
        vi.useRealTimers();
      }
    });

    it("does not check again a server it found asleep and then started", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const container = { running: false };
        library.startAndWaitForPorts.mockImplementation(() => {
          container.running = true;
          return Promise.resolve();
        });
        const server = serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT });

        await server.fetch(request());
        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS * 3);
        await server.fetch(request());

        // Nothing was running, and the first request started the deployed image.
        expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
        expect(library.containerFetch).not.toHaveBeenCalled();
      } finally {
        vi.useRealTimers();
      }
    });

    it("holds a request that comes during the check until that one check settles", async () => {
      resetLibrary();
      let answer: (response: Response) => void = () => undefined;
      library.containerFetch.mockImplementation(
        () =>
          new Promise<Response>((resolve) => {
            answer = resolve;
          }),
      );
      const server = serverWith(true);

      const first = server.fetch(request());
      const second = server.fetch(request());
      await new Promise((resolve) => setTimeout(resolve, 0));

      // Neither reaches the server mid-check, and the second starts no check.
      expect(library.containerFetch).toHaveBeenCalledOnce();
      expect(library.fetch).not.toHaveBeenCalled();
      answer(new Response(null, { headers: { "x-deployed-commit": COMMIT } }));
      expect(await first).toBe(LISTENING);
      expect(await second).toBe(LISTENING);
      expect(library.fetch).toHaveBeenCalledTimes(2);
      expect(library.containerFetch).toHaveBeenCalledOnce();
    });

    it("does not repeat a check that retired the old server", async () => {
      vi.useFakeTimers();
      try {
        resetLibrary();
        const container = { running: true };
        library.containerFetch.mockImplementation(() => Promise.resolve(OLDER()));
        library.stop.mockImplementation(() => {
          container.running = false;
          return Promise.resolve();
        });
        // A second check would now find a server to ask.
        library.startAndWaitForPorts.mockImplementation(() => {
          container.running = true;
          return Promise.resolve();
        });
        const server = serverWithCtx({ container }, { DEPLOYED_COMMIT: COMMIT });

        await server.fetch(request());
        vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS * 3);
        await server.fetch(request());

        expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
        expect(library.containerFetch).toHaveBeenCalledOnce();
        expect(library.stop).toHaveBeenCalledOnce();
      } finally {
        vi.useRealTimers();
      }
    });
  });
});

/** #4118: a redeploy that names the same commit but other settings restarts a running server. */
describe("#4118 the settings check on the first request", () => {
  /** `stop` takes it down and start brings it back, as the library's would. */
  function runningContainer(running = true) {
    const container = { running };
    library.stop.mockImplementation(() => {
      container.running = false;
      return Promise.resolve();
    });
    library.startAndWaitForPorts.mockImplementation(() => {
      container.running = true;
      return Promise.resolve();
    });
    return container;
  }

  beforeEach(() => {
    resetLibrary();
  });

  it("pins its storage key", () => {
    expect(SETTINGS_FINGERPRINT_KEY).toBe("jackioh:server.settings:fingerprint");
    expect(SETTINGS_FINGERPRINT_KEY).not.toBe(TOLD_AT_KEY);
  });

  it("stops a server on the deployed commit whose settings changed, and the request starts the new one", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const container = runningContainer();
    const storage = memoryStorage();

    expect(await serverWithCtx({ container, storage }, CHANGED).fetch(request())).toBe(LISTENING);

    expect(library.stop).toHaveBeenCalledWith("SIGTERM");
    expect(library.destroy).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
    expect(library.startAndWaitForPorts.mock.invocationCallOrder[0]).toBeGreaterThan(library.stop.mock.invocationCallOrder[0]!);
    expect(warn.mock.calls.filter(([message]) => message === "server.settings_changed")).toEqual([["server.settings_changed"]]);
    expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(await settingsFingerprint(CHANGED));
  });

  it("waits RETIRE_WAIT_MS for it, then destroys it", async () => {
    // `setImmediate` stays real: the digest settles on the event loop, which a fake clock does not drive.
    vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"] });
    try {
      resetLibrary();
      vi.spyOn(console, "warn").mockImplementation(() => undefined);
      const storage = memoryStorage();
      // Waits for the stop, not a count of turns: on a busy runner the digest can take more.
      const stopped = new Promise<void>((resolve) => {
        library.stop.mockImplementation(() => {
          resolve();
          return Promise.resolve();
        });
      });

      const fetching = serverWithCtx({ container: { running: true }, storage }, CHANGED).fetch(request());
      await stopped;
      // Still draining: the destroy has to wait for the full wait, not a skipped or shortened one.
      await vi.advanceTimersByTimeAsync(29_000);
      expect(library.stop).toHaveBeenCalledWith("SIGTERM");
      expect(library.destroy).not.toHaveBeenCalled();
      // Past the wait: the server is still up, so it is destroyed.
      await vi.advanceTimersByTimeAsync(1_000);
      expect(library.destroy).toHaveBeenCalledOnce();
      await fetching;

      expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(await settingsFingerprint(CHANGED));
    } finally {
      vi.useRealTimers();
    }
  });

  it("counts a missing fingerprint as changed", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const container = runningContainer();
    const storage = memoryStorage(new Map());

    await serverWithCtx({ container, storage }, SETTINGS).fetch(request());

    expect(library.stop).toHaveBeenCalledWith("SIGTERM");
    expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(FINGERPRINT);
  });

  it("stores the fingerprint when no server runs, and a new object on that storage leaves the server it started", async () => {
    const container = runningContainer(false);
    const storage = memoryStorage(new Map());

    await serverWithCtx({ container, storage }, SETTINGS).fetch(request());

    expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(FINGERPRINT);
    expect(library.containerFetch).not.toHaveBeenCalled();

    // A restart of the object: same storage, settings and server.
    expect(await serverWithCtx({ container, storage }, SETTINGS).fetch(request())).toBe(LISTENING);

    expect(library.containerFetch).toHaveBeenCalledOnce();
    expect(library.stop).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
  });

  it("does not loop: after retiring for changed settings, a new object with the same settings leaves the server", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const container = runningContainer();
    const storage = memoryStorage();

    await serverWithCtx({ container, storage }, CHANGED).fetch(request());
    await serverWithCtx({ container, storage }, CHANGED).fetch(request());

    expect(library.stop).toHaveBeenCalledOnce();
    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
  });

  it("remembers the settings after retiring an older commit too", async () => {
    const container = runningContainer();
    const storage = memoryStorage(new Map());
    library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": "older" } }));

    await serverWithCtx({ container, storage }, SETTINGS).fetch(request());

    expect(library.stop).toHaveBeenCalledOnce();
    expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(FINGERPRINT);

    // The started server is on the deployed commit: a new object leaves it.
    library.containerFetch.mockResolvedValue(new Response(null, { headers: { "x-deployed-commit": COMMIT } }));
    await serverWithCtx({ container, storage }, SETTINGS).fetch(request());

    expect(library.stop).toHaveBeenCalledOnce();
  });

  it("leaves the server running when the stored fingerprint cannot be read, and asks again after the retry interval", async () => {
    vi.useFakeTimers();
    try {
      resetLibrary();
      const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
      const container = runningContainer();
      const storage = memoryStorage();
      storage.get.mockRejectedValueOnce(new Error("storage down"));
      const env = { ...CHANGED, DATABASE_URL: SECRET };
      const server = serverWithCtx({ container, storage }, env);

      expect(await server.fetch(request())).toBe(LISTENING);
      expect(library.stop).not.toHaveBeenCalled();
      expect(warn).toHaveBeenCalledWith("server.settings_unreadable", expect.any(Error));
      expect(logged(warn)).not.toContain("hunter2");
      expect(logged(warn)).not.toContain(await settingsFingerprint(env));

      // The storage reads again, and the settings are not the ones the server started with.
      vi.advanceTimersByTime(IMAGE_CHECK_RETRY_MS);
      expect(await server.fetch(request())).toBe(LISTENING);
      expect(library.stop).toHaveBeenCalledWith("SIGTERM");
    } finally {
      vi.useRealTimers();
    }
  });

  it("still answers when the fingerprint cannot be written, with no server running", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const container = runningContainer(false);
    const storage = memoryStorage(new Map());
    storage.put.mockRejectedValue(new Error("storage down"));
    const env = { DEPLOYED_COMMIT: COMMIT, DATABASE_URL: SECRET };

    expect(await serverWithCtx({ container, storage }, env).fetch(request())).toBe(LISTENING);

    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
    expect(warn).toHaveBeenCalledWith("server.settings_unwritten", expect.any(Error));
    expect(logged(warn)).not.toContain("hunter2");
    expect(logged(warn)).not.toContain(await settingsFingerprint(env));
  });

  it("still answers when the fingerprint cannot be written after a retire", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const container = runningContainer();
    const storage = memoryStorage();
    storage.put.mockRejectedValue(new Error("storage down"));

    expect(await serverWithCtx({ container, storage }, CHANGED).fetch(request())).toBe(LISTENING);

    expect(library.stop).toHaveBeenCalledWith("SIGTERM");
    expect(warn).toHaveBeenCalledWith("server.settings_unwritten", expect.any(Error));
    expect(logged(warn)).not.toContain(await settingsFingerprint(CHANGED));
  });

  it("stores nothing when the retire fails", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    library.stop.mockRejectedValue(new Error("refused"));
    const storage = memoryStorage();

    expect(await serverWithCtx({ container: { running: true }, storage }, CHANGED).fetch(request())).toBe(LISTENING);

    expect(warn).toHaveBeenCalledWith("server.retire_failed", expect.any(Error));
    expect(storage.put).not.toHaveBeenCalled();
    expect(storage.entries.get(SETTINGS_FINGERPRINT_KEY)).toBe(FINGERPRINT);
  });
});

describe("the Worker's routes", () => {
  beforeEach(() => {
    resetLibrary();
  });

  function routedEnv(fetch: (request: Request) => Promise<Response>): Env {
    return {
      ASSETS: { fetch: vi.fn() },
      SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn((_id: string) => ({ fetch, fetchIfAwake: fetch })) },
    } as unknown as Env;
  }

  it("R4691002 answers a shipped patch's catalog from the edge's cache, and the live one from the server", async () => {
    const held = new Map<string, Response>();
    const cache = {
      match: vi.fn((request: Request) => Promise.resolve(held.get(request.url)?.clone())),
      put: vi.fn((request: Request, response: Response) => {
        held.set(request.url, response);
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    try {
      const fetch = vi.fn((request: Request) =>
        Promise.resolve(
          new URL(request.url).pathname === "/api/catalog"
            ? new Response("{}", { headers: { "Cache-Control": "no-store" } })
            : new Response("{}", { headers: { "Cache-Control": "public, max-age=86400" } }),
        ),
      );
      const env = routedEnv(fetch);
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;

      for (let n = 0; n < 2; n += 1) {
        await worker.fetch(new Request("https://jackioh.com/api/catalog/v0.6.9"), env, ctx);
        await worker.fetch(new Request("https://jackioh.com/api/catalog"), env, ctx);
        await Promise.all(pending);
      }

      const reached = fetch.mock.calls.map(([request]) => new URL(request.url).pathname);
      expect(reached).toEqual(["/api/catalog/v0.6.9", "/api/catalog", "/api/catalog"]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R5365000 answers a public stats read with a query string from the edge's cache, and an authed one from the server", async () => {
    const held = new Map<string, Response>();
    const cache = {
      match: vi.fn((request: Request) => Promise.resolve(held.get(request.url)?.clone())),
      put: vi.fn((request: Request, response: Response) => {
        held.set(request.url, response);
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    try {
      const fetch = vi.fn((request: Request) =>
        Promise.resolve(
          new URL(request.url).pathname === "/api/stats/loading"
            ? new Response("{}", { headers: { "Cache-Control": "no-store" } })
            : new Response("{}", { headers: { "Cache-Control": "public, max-age=300" } }),
        ),
      );
      const env = routedEnv(fetch);
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;

      for (let n = 0; n < 2; n += 1) {
        await worker.fetch(new Request("https://jackioh.com/api/stats/cards?mode=all&face=all"), env, ctx);
        await worker.fetch(new Request("https://jackioh.com/api/stats/loading"), env, ctx);
        await worker.fetch(
          new Request("https://jackioh.com/api/stats/cards?mode=all&face=all", {
            headers: { authorization: "test-session" },
          }),
          env,
          ctx,
        );
        await Promise.all(pending);
      }

      const reached = fetch.mock.calls.map(([request]) => new URL(request.url).pathname);
      expect(reached).toEqual([
        "/api/stats/cards",
        "/api/stats/loading",
        "/api/stats/cards",
        "/api/stats/loading",
        "/api/stats/cards",
      ]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R6128000 answers a repeated public players list read from the edge's cache, and an authed one from the server", async () => {
    const held = new Map<string, Response>();
    const cache = {
      match: vi.fn((request: Request) => Promise.resolve(held.get(request.url)?.clone())),
      put: vi.fn((request: Request, response: Response) => {
        held.set(request.url, response);
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    try {
      const fetch = vi.fn((_request: Request) =>
        Promise.resolve(new Response("{\"players\":[]}", { headers: { "Cache-Control": "public, max-age=60" } })),
      );
      const env = routedEnv(fetch);
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;

      for (let n = 0; n < 3; n += 1) {
        const answer = await worker.fetch(new Request("https://jackioh.com/api/stats/players?search=ann&page=2"), env, ctx);
        expect(await answer.text()).toBe("{\"players\":[]}");
        await worker.fetch(new Request("https://jackioh.com/api/stats/player", { headers: { authorization: "test-session" } }), env, ctx);
        await Promise.all(pending);
      }

      // Three reads of the list reach the server once; the caller's own statistics every time.
      const reached = fetch.mock.calls.map(([request]) => {
        const url = new URL(request.url);
        return `${url.pathname}${url.search}`;
      });
      expect(reached).toEqual([
        "/api/stats/players?search=ann&page=2",
        "/api/stats/player",
        "/api/stats/player",
        "/api/stats/player",
      ]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R6005000 answers a stats read an hour after the first from the edge's cache, the container never started for it", async () => {
    // Holds each answer for its Cache-Control max-age, as the data centre's cache does.
    const held = new Map<string, { answer: Response; until: number }>();
    const cache = {
      match: vi.fn((request: Request) => {
        const kept = held.get(request.url);
        return Promise.resolve(kept !== undefined && Date.now() < kept.until ? kept.answer.clone() : undefined);
      }),
      put: vi.fn((request: Request, answer: Response) => {
        const maxAge = Number(/max-age=(\d+)/u.exec(answer.headers.get("Cache-Control") ?? "")?.[1] ?? 0);
        held.set(request.url, { answer, until: Date.now() + maxAge * 1000 });
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      const start = Date.UTC(2026, 11, 8, 12);
      vi.setSystemTime(start);
      const container = { running: false };
      const sleeping = serverWithCtx({ container, waitUntil: vi.fn() }, SETTINGS);
      const env = {
        ...SETTINGS,
        ASSETS: { fetch: vi.fn() },
        SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn(() => sleeping) },
      } as unknown as Env;
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;
      let figures = "first";
      library.fetch.mockImplementation(() =>
        Promise.resolve(new Response(figures, { headers: { "Cache-Control": "public, max-age=300" } })),
      );
      const read = async (): Promise<string> => {
        const answer = await worker.fetch(new Request("https://jackioh.com/api/stats/cards?mode=all"), env, ctx);
        await Promise.all(pending);
        return answer.text();
      };

      // The first read wakes the sleeping server, which then goes back to sleep.
      expect(await read()).toBe("first");
      expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
      container.running = false;
      library.startAndWaitForPorts.mockClear();
      library.fetch.mockClear();

      // An hour on, the copy is fresh: nothing reaches the server.
      vi.setSystemTime(start + 3_600_000);
      expect(await read()).toBe("first");
      // Seven hours on it is stale, and the sleeping server is left asleep.
      vi.setSystemTime(start + 7 * 3_600_000);
      figures = "second";
      expect(await read()).toBe("first");
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();

      // Once a game wakes it, a stale read is answered at once and refreshed behind it.
      container.running = true;
      expect(await read()).toBe("first");
      expect(library.fetch).toHaveBeenCalledOnce();
      expect(await read()).toBe("second");
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    }
  });

  it("R6165000 answers a sleeping server's loading check itself, so a /stats visit the edge's copies answer starts no container", async () => {
    const held = new Map<string, Response>();
    const cache = {
      match: vi.fn((request: Request) => Promise.resolve(held.get(request.url)?.clone())),
      put: vi.fn((request: Request, answer: Response) => {
        held.set(request.url, answer);
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    try {
      const container = { running: false };
      const sleeping = serverWithCtx({ container, waitUntil: vi.fn() }, SETTINGS);
      const env = {
        ...SETTINGS,
        ASSETS: { fetch: vi.fn() },
        SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn(() => sleeping) },
      } as unknown as Env;
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;
      const running = { loading: true, step: 2, steps: 3, elapsedMs: 4_000, expectedMs: 9_000, loadedAgoMs: null };
      library.fetch.mockImplementation((request: Request) =>
        Promise.resolve(
          new URL(request.url).pathname === "/api/stats/loading"
            ? Response.json(running, { headers: { "Cache-Control": "no-store" } })
            : new Response("figures", { headers: { "Cache-Control": "public, max-age=300" } }),
        ),
      );
      const visit = async (): Promise<unknown> => {
        await worker.fetch(new Request("https://jackioh.com/api/stats/cards?mode=all"), env, ctx);
        const answer = await worker.fetch(new Request("https://jackioh.com/api/stats/loading"), env, ctx);
        await Promise.all(pending);
        expect(answer.headers.get("Cache-Control")).toBe("no-store");
        return answer.json();
      };

      // Wakes the server, kept at the edge; then it sleeps.
      await worker.fetch(new Request("https://jackioh.com/api/stats/cards?mode=all"), env, ctx);
      await Promise.all(pending);
      container.running = false;
      library.startAndWaitForPorts.mockClear();
      library.fetch.mockClear();

      // The whole visit answered at the edge.
      expect(await visit()).toEqual({
        loading: false,
        step: 0,
        steps: STATS_LOAD_STEPS,
        elapsedMs: 0,
        expectedMs: null,
        loadedAgoMs: null,
      });
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();

      // An awake server answers, so its load shows.
      container.running = true;
      expect(await visit()).toEqual(running);
      expect(library.fetch).toHaveBeenCalledOnce();
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R6190000 amends R6128000: a players read a minute after the cached one reaches the server, one inside the minute does not", async () => {
    // Holds each answer for its Cache-Control max-age, as the data centre's cache does.
    const held = new Map<string, { answer: Response; until: number }>();
    const cache = {
      match: vi.fn((request: Request) => {
        const kept = held.get(request.url);
        return Promise.resolve(kept !== undefined && Date.now() < kept.until ? kept.answer.clone() : undefined);
      }),
      put: vi.fn((request: Request, answer: Response) => {
        const maxAge = Number(/max-age=(\d+)/u.exec(answer.headers.get("Cache-Control") ?? "")?.[1] ?? 0);
        held.set(request.url, { answer, until: Date.now() + maxAge * 1000 });
        return Promise.resolve();
      }),
    };
    vi.stubGlobal("caches", { default: cache });
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      const start = Date.UTC(2026, 11, 8, 12);
      vi.setSystemTime(start);
      const container = { running: false };
      const sleeping = serverWithCtx({ container, waitUntil: vi.fn() }, SETTINGS);
      const env = {
        ...SETTINGS,
        ASSETS: { fetch: vi.fn() },
        SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn(() => sleeping) },
      } as unknown as Env;
      const pending: Promise<unknown>[] = [];
      const ctx = {
        waitUntil: (promise: Promise<unknown>) => {
          pending.push(promise);
        },
        passThroughOnException: vi.fn(),
      } as unknown as ExecutionContext;
      let players = "first";
      library.fetch.mockImplementation(() =>
        Promise.resolve(new Response(players, { headers: { "Cache-Control": "public, max-age=60" } })),
      );
      const read = async (): Promise<string> => {
        const answer = await worker.fetch(new Request("https://jackioh.com/api/stats/players?search=ann&page=2"), env, ctx);
        await Promise.all(pending);
        return answer.text();
      };

      // The first read wakes the sleeping server, which then goes back to sleep.
      expect(await read()).toBe("first");
      expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
      container.running = false;
      library.startAndWaitForPorts.mockClear();
      library.fetch.mockClear();

      // Thirty seconds on, the copy is still alive: nothing reaches the server.
      vi.setSystemTime(start + 30_000);
      expect(await read()).toBe("first");
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();

      // A minute and a second on, the copy has expired: the server is reached and woken.
      vi.setSystemTime(start + 61_000);
      players = "second";
      expect(await read()).toBe("second");
      expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
      expect(library.fetch).toHaveBeenCalledOnce();
    } finally {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    }
  });

  it("answers anything that is neither the server's nor a kept folder's with 404", async () => {
    const env = routedEnv(() => Promise.resolve(new Response("unreached")));
    const answer = await worker.fetch(new Request("https://jackioh.com/login"), env, REQUEST_CTX);

    expect(answer.status).toBe(404);
    expect(await answer.text()).toBe("Not found");
    expect(env.SERVER.get).not.toHaveBeenCalled();
  });

  it("#4297 carries the static security headers on its own 404", async () => {
    const env = routedEnv(() => Promise.resolve(new Response("unreached")));
    const answer = await worker.fetch(new Request("https://jackioh.com/login"), env, REQUEST_CTX);

    expect(answer.headers.get("X-Content-Type-Options")).toBe("nosniff");
    expect(answer.headers.get("X-Frame-Options")).toBe("DENY");
    expect(answer.headers.get("Referrer-Policy")).toBe("strict-origin-when-cross-origin");
    expect(answer.headers.get("Strict-Transport-Security")).toBe("max-age=31536000; includeSubDomains");
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
  });

  it("hands the object no caller-set container port, on a request, a socket's upgrade and the loading check", async () => {
    const fetch = vi.fn((_request: Request) => Promise.resolve(new Response("from the server")));
    const env = routedEnv(fetch);
    const port = { "cf-container-target-port": "9229" };

    await worker.fetch(new Request("https://jackioh.com/api/queue", { method: "POST", headers: port, body: "{}" }), env, REQUEST_CTX);
    await worker.fetch(new Request("https://jackioh.com/ws/match?matchId=m1", { headers: { ...port, Upgrade: "websocket" } }), env, REQUEST_CTX);
    await worker.fetch(new Request("https://jackioh.com/api/stats/loading", { headers: port }), env, REQUEST_CTX);

    expect(fetch).toHaveBeenCalledTimes(3);
    for (const [sent] of fetch.mock.calls) {
      expect(sent.headers.has("cf-container-target-port"), sent.url).toBe(false);
    }
    expect(fetch.mock.calls[1]?.[0].headers.get("Upgrade")).toBe("websocket");
  });

  it("forwards the server's paths through the one instance, without the caller's address", async () => {
    const fetch = vi.fn((_request: Request) => Promise.resolve(new Response("from the server")));
    const env = routedEnv(fetch);
    const answer = await worker.fetch(
      new Request("https://jackioh.com/api/catalog", { headers: { "X-Forwarded-For": "spoofed" } }),
      env,
      REQUEST_CTX,
    );

    expect(env.SERVER.idFromName).toHaveBeenCalledWith("main");
    expect(env.SERVER.get).toHaveBeenCalledWith("main", { locationHint: "enam" });
    expect(fetch).toHaveBeenCalledOnce();
    const forwarded = fetch.mock.calls[0]?.[0] as Request;
    expect(forwarded.headers.has("X-Forwarded-For")).toBe(false);
    expect(await answer.text()).toBe("from the server");
    // #4297: proxied /api/* answers gain nothing.
    expect(answer.headers.get("X-Content-Type-Options")).toBeNull();
    expect(answer.headers.get("Strict-Transport-Security")).toBeNull();
  });

  it("#4017 forwards a socket's ?token= to the server and logs nothing that holds it", async () => {
    const fetch = vi.fn((_request: Request) => Promise.resolve(new Response("from the server")));
    const env = routedEnv(fetch);
    const spies = (["log", "info", "warn", "error", "debug"] as const).map((level) =>
      vi.spyOn(console, level).mockImplementation(() => undefined),
    );
    try {
      await worker.fetch(new Request("https://jackioh.com/ws/match?matchId=m1&token=SECRET-TOKEN"), env, REQUEST_CTX);

      const forwarded = fetch.mock.calls[0]?.[0] as Request;
      expect(new URL(forwarded.url).searchParams.get("token")).toBe("SECRET-TOKEN");
      for (const spy of spies) expect(JSON.stringify(spy.mock.calls)).not.toContain("SECRET-TOKEN");
    } finally {
      for (const spy of spies) spy.mockRestore();
    }
  });
});

describe("#6003 R6003000 a path the server does not route starts no container", () => {
  beforeEach(() => {
    resetLibrary();
  });

  /** The Worker in front of a real `Server` object, whose container library is the fake above. */
  function objectEnv(object: Server): Env {
    const stub = {
      fetch: (request: Request) => object.fetch(request),
      sweepDaily: () => object.sweepDaily(),
      tellUnreachable: vi.fn(() => Promise.resolve()),
    };
    return {
      ASSETS: { fetch: vi.fn() },
      SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn((_id: string) => stub) },
    } as unknown as Env;
  }

  it("R6003000 answers /api/.env, /api/v1/.env and /api/nope 404 itself, and /api/catalog, /readyz, /healthz and a socket's upgrade still reach the server", async () => {
    const env = objectEnv(serverWith(true));

    for (const path of ["/api/.env", "/api/v1/.env", "/api/nope", "/api/catalog/.env"]) {
      const answer = await worker.fetch(new Request(`https://jackioh.com${path}`), env, REQUEST_CTX);
      expect(answer.status, path).toBe(404);
      expect(answer.headers.get("X-Content-Type-Options"), path).toBe("nosniff");
      expect(answer.headers.get("Strict-Transport-Security"), path).toBe("max-age=31536000; includeSubDomains");
      expect(answer.headers.get("Cache-Control"), path).toBe("no-store");
    }
    expect(env.SERVER.get).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();

    await worker.fetch(new Request("https://jackioh.com/api/catalog"), env, REQUEST_CTX);
    await worker.fetch(new Request("https://jackioh.com/ws/match?matchId=m1", { headers: { Upgrade: "websocket" } }), env, REQUEST_CTX);
    await worker.scheduled({ cron: "23 14 * * *" } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX);

    // CLAUDE.md rule 13: the deploys' poll, a socket, the daily wake-up and the image check all still reach it.
    const reached = library.fetch.mock.calls.map(([request]) => new URL(request.url).pathname);
    expect(reached).toEqual(["/api/catalog", "/ws/match", "/readyz"]);
    expect(library.fetch.mock.calls[1]?.[0].headers.get("Upgrade")).toBe("websocket");
    expect(library.containerFetch).toHaveBeenCalledWith("http://container/healthz", { signal: expect.any(AbortSignal) as unknown }, SERVER_PORT);
  });

  it("R6003000 a sleeping server stays asleep for a probe, and a routed request still starts it", async () => {
    const env = objectEnv(serverWith(false));

    await worker.fetch(new Request("https://jackioh.com/api/staging/.env"), env, REQUEST_CTX);
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();

    await worker.fetch(new Request("https://jackioh.com/api/catalog"), env, REQUEST_CTX);
    expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
  });

  it("R6003000 a path outside /api/ and /ws/ gets the Worker's 404 and starts nothing", async () => {
    const env = objectEnv(serverWith(true));

    for (const path of ["/foo", "/apix/catalog", "/wsx/match"]) {
      for (const method of ["GET", "POST"]) {
        const answer = await worker.fetch(new Request(`https://jackioh.com${path}`, { method }), env, REQUEST_CTX);
        expect(answer.status, `${method} ${path}`).toBe(404);
        expect(await answer.text(), `${method} ${path}`).toBe("Not found");
      }
    }
    expect(env.SERVER.get).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
  });

  it("R6416000 answers a headerless OPTIONS and a NUL-decoding path 404 itself, and a preflight carrying Access-Control-Request-Method still reaches the server", async () => {
    const env = objectEnv(serverWith(true));

    for (const [method, url] of [
      ["OPTIONS", "https://jackioh.com/api/catalog"],
      ["GET", "https://jackioh.com/api/catalog/%00"],
    ] as const) {
      const answer = await worker.fetch(new Request(url, { method }), env, REQUEST_CTX);
      expect(answer.status, `${method} ${new URL(url).pathname}`).toBe(404);
      expect(answer.headers.get("X-Content-Type-Options"), url).toBe("nosniff");
      expect(answer.headers.get("Strict-Transport-Security"), url).toBe("max-age=31536000; includeSubDomains");
    }
    // A probe path stays a probe with the header.
    const probe = await worker.fetch(
      new Request("https://jackioh.com/api/.env", {
        method: "OPTIONS",
        headers: { "Access-Control-Request-Method": "GET" },
      }),
      env,
      REQUEST_CTX,
    );
    expect(probe.status).toBe(404);
    expect(env.SERVER.get).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();

    await worker.fetch(
      new Request("https://jackioh.com/api/catalog", {
        method: "OPTIONS",
        headers: { "Access-Control-Request-Method": "GET" },
      }),
      env,
      REQUEST_CTX,
    );
    expect(library.fetch).toHaveBeenCalledOnce();
  });

  it("R6003000 /readyz, /healthz, /daily-sweep and /daily-next answer 404 from outside as before, and the cron's sweep and the image check still reach the server", async () => {
    const env = objectEnv(serverWith(true));

    for (const path of [READY_PATH, HEALTH_PATH, DAILY_SWEEP_PATH, DAILY_NEXT_PATH, DASHBOARD_SUMMARY_PATH]) {
      for (const method of ["GET", "POST", "OPTIONS"]) {
        const answer = await worker.fetch(new Request(`https://jackioh.com${path}`, { method }), env, REQUEST_CTX);
        expect(answer.status, `${method} ${path}`).toBe(404);
        expect(answer.headers.get("X-Content-Type-Options"), path).toBe("nosniff");
      }
      // #6022: the dashboard's binding reaches no more of them than the public does.
      const viaAdmin = await new Admin(REQUEST_CTX, env).fetch(new Request(`https://jackioh.com${path}`));
      expect(viaAdmin.status, `Admin ${path}`).toBe(404);
    }
    expect(env.SERVER.get).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();

    await worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX);

    const swept = library.fetch.mock.calls.map(([request]) => `${request.method} ${new URL(request.url).pathname}`);
    expect(swept).toEqual([`POST ${DAILY_SWEEP_PATH}`]);
    expect(library.containerFetch).toHaveBeenCalledWith("http://container/healthz", { signal: expect.any(AbortSignal) as unknown }, SERVER_PORT);
  });

  it("R6003000 writes no log line of its own for what it refuses: the invocation's own line carries the 404", async () => {
    const env = objectEnv(serverWith(true));
    const logs = [vi.spyOn(console, "log"), vi.spyOn(console, "warn"), vi.spyOn(console, "error")].map((spy) =>
      spy.mockImplementation(() => undefined),
    );
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      const hour = 3_600_000;
      vi.setSystemTime(500_000 * hour);
      await worker.fetch(new Request("https://jackioh.com/api/.env"), env, REQUEST_CTX);
      await worker.fetch(new Request("https://jackioh.com/api/wp-login.php"), env, REQUEST_CTX);
      vi.setSystemTime(500_001 * hour);
      await worker.fetch(new Request("https://jackioh.com/api/nope"), env, REQUEST_CTX);

      for (const log of logs) expect(log).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
      for (const log of logs) log.mockRestore();
    }
  });
});

/** Lets a cancel pass down every pipe to the container's own body. */
async function settled(): Promise<void> {
  for (let i = 0; i < 10; i++) await new Promise((resolve) => setImmediate(resolve));
}

describe("#6076 the Server object ends every answer it asks its own container for", () => {
  beforeEach(resetLibrary);

  it("the hourly sweep keeps the status and cancels the answer", async () => {
    const swept = watched("swept");
    library.fetch.mockResolvedValue(swept.answer);

    expect(await serverWith(true).sweepDaily()).toBe(200);
    await settled();

    expect(swept.ended()).toBe("cancelled");
  });

  it("the image check reads the commit and cancels the answer", async () => {
    const health = watched("ok", { headers: { "x-deployed-commit": COMMIT } });
    library.containerFetch.mockResolvedValue(health.answer);

    await serverWith(true).fetch(request());
    await settled();

    expect(health.ended()).toBe("cancelled");
    expect(library.stop).not.toHaveBeenCalled();
  });

  it("an image check answered 500 is cancelled too, and still counts as a failed check", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      const health = watched("Failed to start container", { status: 500 });
      library.containerFetch.mockResolvedValue(health.answer);

      await serverWith(true).fetch(request());
      await settled();

      expect(health.ended()).toBe("cancelled");
      expect(warn).toHaveBeenCalledWith("server.image_check_failed", 500);
      expect(library.stop).not.toHaveBeenCalled();
    } finally {
      warn.mockRestore();
    }
  });

  it("R4691000 the next due time's answer is read to its end, and one answered 500 is cancelled", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      const said = watched(JSON.stringify({ nextDueAt: null }));
      library.containerFetch.mockResolvedValue(said.answer);
      const storage = memoryStorage();
      await serverWith(true, storage).onActivityExpired();
      await settled();
      expect(said.ended()).toBe("read");
      expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: null });

      const failed = watched("down", { status: 500 });
      library.containerFetch.mockResolvedValue(failed.answer);
      await serverWith(true).onActivityExpired();
      await settled();
      expect(failed.ended()).toBe("cancelled");
      expect(warn).toHaveBeenCalledWith("server.daily_next_failed", 500);
    } finally {
      warn.mockRestore();
    }
  });

  it("R6005000 a refresh's answer is read to its end inside the object, whatever its caller keeps of it", async () => {
    const figures = watched("figures", { status: 200, headers: { "Cache-Control": "public, max-age=300" } });
    library.fetch.mockResolvedValue(figures.answer);

    const answer = await serverWith(true).fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"));

    expect(figures.ended()).toBe("read");
    expect(answer?.status).toBe(200);
    expect(answer?.headers.get("Cache-Control")).toBe("public, max-age=300");
    expect(await answer?.text()).toBe("figures");
  });

  it("R6005000 a refresh's answer with nothing in it is handed on with no body", async () => {
    library.fetch.mockResolvedValue(new Response(null, { status: 304 }));

    const answer = await serverWith(true).fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"));

    expect(answer?.status).toBe(304);
    expect(answer?.body).toBeNull();
  });

  it("R6005000 a context that names no container answers no refresh and wakes nothing", async () => {
    const answer = await serverWithCtx({}, SETTINGS).fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"));

    expect(answer).toBeUndefined();
    expect(library.fetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
  });

  it.each([200, 503])("the daily wake-up reads /readyz's status %i and cancels the answer", async (status) => {
    const ready = watched("ready or not", { status });
    const env = {
      SERVER: {
        idFromName: vi.fn((name: string) => name),
        get: vi.fn(() => ({ fetch: () => Promise.resolve(ready.answer), tellUnreachable: () => Promise.resolve() })),
      },
    } as unknown as Env;

    await worker.scheduled({} as Parameters<typeof worker.scheduled>[0], env, CRON_CTX).catch(() => undefined);
    await settled();

    expect(ready.ended()).toBe("cancelled");
  });

  it("a body that cannot be cancelled is logged, and the caller still gets what it asked for", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      const body = new ReadableStream<Uint8Array>({
        cancel() {
          throw new Error("no cancel");
        },
      });
      library.fetch.mockResolvedValue(new Response(body, { status: 202 }));

      expect(await serverWith(true).sweepDaily()).toBe(202);
      expect(warn).toHaveBeenCalledWith("server.body_unended", expect.any(Error));
    } finally {
      warn.mockRestore();
    }
  });

  /** A source file's code: no block or line comment. */
  function code(source: string): string {
    const lines = source.replace(/\/\*[\s\S]*?\*\//gu, "").split("\n");
    return lines.filter((line) => !line.trimStart().startsWith("//")).join("\n");
  }

  /** The text of `ask`'s body in index.ts: from its signature to the brace that closes it. */
  function askBody(index: string): string {
    const start = index.indexOf("private async ask<T>(");
    expect(start, "index.ts has no ask helper").toBeGreaterThan(-1);
    let depth = 0;
    for (let at = index.indexOf("{\n", start); at < index.length; at++) {
      if (index[at] === "{") depth++;
      if (index[at] === "}" && --depth === 0) return index.slice(start, at + 1);
    }
    throw new Error("ask's body never closes");
  }

  it("rule 15: no call to the container outside the ask helper, and none of the object's own fetch", () => {
    const src = dirname(fileURLToPath(import.meta.url));
    const files = readdirSync(src).filter((name) => name.endsWith(".ts") && !/\.(?:test|fake)\.ts$/u.test(name));
    expect(files).toContain("index.ts");
    for (const name of files) {
      let source = code(readFileSync(join(src, name), "utf8"));
      if (name === "index.ts") {
        const ask = askBody(source);
        expect(ask).toContain("this.containerFetch(");
        expect(ask).toContain("this.fetch(");
        expect(ask).toContain("await endBody(answer)");
        source = source.replace(ask, "");
      }
      // The override itself and its call of the library's own are the two that stay.
      const calls = [...source.matchAll(/(?:super\.|this\.)?containerFetch\(/gu)].map((match) => match[0]);
      expect(calls, name).toEqual(name === "index.ts" ? ["containerFetch(", "super.containerFetch("] : []);
      expect(source, name).not.toMatch(/\bthis\s*\.\s*fetch\(/u);
    }
  });
});

describe("#6002 the object's own count of what it has open with its container", () => {
  beforeEach(resetLibrary);

  /** How many requests the object counts open (activity.ts `Activity`). */
  function open(server: Server): number {
    return (server as unknown as { activity: { size: number } }).activity.size;
  }

  it("gives back a request made by URL with a signal once its client hangs up, its answer unread", async () => {
    const server = serverWith(true);
    library.containerFetch.mockResolvedValue(watched("unread").answer);
    const client = new AbortController();

    await server.containerFetch("http://container/api/catalog", { signal: client.signal }, SERVER_PORT);
    await settled();
    expect(open(server)).toBe(1);

    client.abort();
    expect(open(server)).toBe(0);
  });

  it("hands the library a URL with no init or port, as its own signature allows", async () => {
    const server = serverWith(true);
    const reply = new Response(null, { status: 204 });
    library.containerFetch.mockResolvedValue(reply);

    const answer = await server.containerFetch("http://container/api/catalog");

    expect(answer.status).toBe(204);
    expect(library.containerFetch).toHaveBeenCalledWith("http://container/api/catalog", undefined, undefined);
    expect(open(server)).toBe(0);
  });

  it("counts nothing open for a request the library rejects, and passes the rejection on", async () => {
    const server = serverWith(true);
    library.containerFetch.mockRejectedValue(new Error("gone"));

    await expect(server.containerFetch("http://container/api/catalog", {}, SERVER_PORT)).rejects.toThrow("gone");

    expect(open(server)).toBe(0);
  });
});

describe("the daily wake-up", () => {
  function scheduledEnv(status: number): { env: Env; fetch: ReturnType<typeof vi.fn> } {
    const fetch = vi.fn(() => Promise.resolve(new Response(status === 200 ? "ready" : "not ready", { status })));
    const tellUnreachable = vi.fn(() => Promise.resolve());
    const env = {
      SERVER: { idFromName: vi.fn((name: string) => name), get: vi.fn((_id: string) => ({ fetch, tellUnreachable })) },
    } as unknown as Env;
    return { env, fetch };
  }

  it("asks the server for readiness", async () => {
    const { env, fetch } = scheduledEnv(200);

    await worker.scheduled({} as Parameters<typeof worker.scheduled>[0], env, CRON_CTX);

    expect(env.SERVER.idFromName).toHaveBeenCalledWith("main");
    expect(fetch).toHaveBeenCalledOnce();
    expect((fetch.mock.calls[0]?.[0] as Request).url).toBe("http://container/readyz");
  });

  it("fails naming the path and the status when the server is not ready", async () => {
    const { env } = scheduledEnv(500);

    await expect(worker.scheduled({} as Parameters<typeof worker.scheduled>[0], env, CRON_CTX)).rejects.toThrow(
      "the server's /readyz answered 500",
    );
  });

  it("CLAUDE.md rule 13: the daily cron still asks for readiness, not the sweep", async () => {
    const { env, fetch } = scheduledEnv(200);

    await worker.scheduled({ cron: "23 14 * * *" } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX);

    expect((fetch.mock.calls[0]?.[0] as Request).url).toBe("http://container/readyz");
  });
});

describe("#3727 the daily games' hourly sweep", () => {
  function sweepEnv(status: number | null): { env: Env; sweepDaily: ReturnType<typeof vi.fn> } {
    const sweepDaily = vi.fn(() => Promise.resolve(status));
    const fetch = vi.fn();
    const tellUnreachable = vi.fn(() => Promise.resolve());
    const env = {
      SERVER: {
        idFromName: vi.fn((name: string) => name),
        get: vi.fn((_id: string) => ({ fetch, sweepDaily, tellUnreachable })),
      },
    } as unknown as Env;
    return { env, sweepDaily };
  }

  it("asks the server object for the sweep on the hourly cron", async () => {
    const { env, sweepDaily } = sweepEnv(200);

    await worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX);

    expect(env.SERVER.idFromName).toHaveBeenCalledWith("main");
    expect(sweepDaily).toHaveBeenCalledOnce();
  });

  it("fails naming the path and the status when the sweep fails", async () => {
    const { env } = sweepEnv(500);

    await expect(
      worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX),
    ).rejects.toThrow("the server's /daily-sweep answered 500");
  });

  it("fails on a status below 2xx and passes the last 2xx", async () => {
    await expect(
      worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], sweepEnv(199).env, CRON_CTX),
    ).rejects.toThrow("the server's /daily-sweep answered 199");
    await expect(
      worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], sweepEnv(299).env, CRON_CTX),
    ).resolves.toBeUndefined();
  });

  it("R4691000 a server left asleep is no failure", async () => {
    const { env } = sweepEnv(null);

    await expect(
      worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], env, CRON_CTX),
    ).resolves.toBeUndefined();
  });
});

describe("R9833000 the staff dashboard's summary", () => {
  const SUMMARY = JSON.stringify({ asOf: 1, accounts: { people: 4, seen: [] }, rows: [] });
  const paths = () => library.containerFetch.mock.calls.map(([url]) => new URL(String(url)).pathname);
  /** What `Dashboard` asks: the object, and nothing that could start its container. */
  const read = (server: Server) =>
    new Dashboard(REQUEST_CTX, { SERVER: { idFromName: vi.fn(), get: () => server } } as unknown as Env).summary();

  beforeEach(() => {
    resetLibrary();
    library.containerFetch.mockImplementation((url) =>
      Promise.resolve(new URL(String(url)).pathname === DASHBOARD_SUMMARY_PATH ? new Response(SUMMARY) : Response.json({ nextDueAt: null }, { headers: { "x-deployed-commit": COMMIT } })),
    );
  });

  it("R9833000 is kept as the server goes to sleep, then read from the object without waking it", async () => {
    const storage = memoryStorage();
    await serverWith(true, storage).onActivityExpired();
    expect(paths()).toEqual([DAILY_NEXT_PATH, DASHBOARD_SUMMARY_PATH]);
    expect(library.onActivityExpired).toHaveBeenCalledOnce();
    vi.clearAllMocks();

    const asleep = serverWith(false, storage);
    await asleep.onStart();
    expect(await read(asleep)).toBe(SUMMARY);
    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
  });

  it("R9833000 is kept again at the hourly sweep of a running server, and not asked of one left asleep", async () => {
    library.fetch.mockResolvedValue(new Response("{}", { status: 200 }));
    const storage = memoryStorage();
    expect(await serverWith(true, storage).sweepDaily()).toBe(200);
    expect(storage.entries.get(SUMMARY_KEY)).toBe(SUMMARY);

    library.containerFetch.mockClear();
    storage.entries.set(DAILY_NEXT_DUE_KEY, { at: null });
    const log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    expect(await serverWith(false, storage).sweepDaily()).toBeNull();
    log.mockRestore();
    expect(library.containerFetch).not.toHaveBeenCalled();
  });

  it.each([
    ["a refusal", () => Promise.resolve(new Response("no", { status: 500 }))],
    ["another shape", () => Promise.resolve(Response.json({ rows: [] }))],
    ["no JSON", () => Promise.resolve(new Response("<html>"))],
    ["no answer", () => Promise.reject(new Error("timed out"))],
  ])("R9833000 %s leaves the last one, and the server still sleeps", async (_, answer) => {
    const storage = memoryStorage();
    storage.entries.set(SUMMARY_KEY, SUMMARY);
    library.containerFetch.mockImplementation(answer);
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    await serverWith(true, storage).onActivityExpired();
    warn.mockRestore();
    expect(await read(serverWith(false, storage))).toBe(SUMMARY);
    expect(library.onActivityExpired).toHaveBeenCalledOnce();
  });

  it("R9833000 is null before the first, and the entrypoint answers nothing else", async () => {
    expect(await read(serverWith(false))).toBeNull();
    expect(Object.getOwnPropertyNames(Dashboard.prototype).sort()).toEqual(["constructor", "summary"]);
  });
});

describe("R4691000 the hourly sweep wakes a sleeping server only once one is due", () => {
  beforeEach(resetLibrary);
  afterEach(() => {
    vi.useRealTimers();
  });

  const NOW = 1_800_000_000_000;
  const HOUR_MS = 3_600_000;

  /** `SETTINGS`' fingerprint and, when given, the kept due time. */
  function keeping(at?: number | null) {
    const storage = memoryStorage();
    if (at !== undefined) storage.entries.set(DAILY_NEXT_DUE_KEY, { at });
    return storage;
  }

  /** The sweeps `library.fetch` was asked for. */
  function sweeps(): Request[] {
    return library.fetch.mock.calls
      .map(([request]) => request)
      .filter((request) => new URL(request.url).pathname === DAILY_SWEEP_PATH);
  }

  it("R4691000 leaves a sleeping server asleep while its next due time is still to come", async () => {
    vi.useFakeTimers({ now: NOW });
    const log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    try {
      expect(await serverWith(false, keeping(NOW + HOUR_MS)).sweepDaily()).toBeNull();
      expect(await serverWith(false, keeping(null)).sweepDaily()).toBeNull();

      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();
      expect(log.mock.calls).toEqual([
        ["server.daily_sweep.asleep", NOW + HOUR_MS],
        ["server.daily_sweep.asleep", null],
      ]);
    } finally {
      log.mockRestore();
    }
  });

  it("R4691000 wakes and sweeps a sleeping server once its time has come, or when it left none", async () => {
    vi.useFakeTimers({ now: NOW });
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      for (const storage of [keeping(NOW), keeping(NOW - HOUR_MS), keeping()]) {
        library.fetch.mockClear();
        library.startAndWaitForPorts.mockClear();
        expect(await serverWith(false, storage).sweepDaily()).toBe(200);
        expect(library.startAndWaitForPorts).toHaveBeenCalledOnce();
        expect(sweeps()).toHaveLength(1);
        expect(sweeps()[0]?.method).toBe("POST");
      }
      // No time kept is no storage failure.
      expect(warn.mock.calls.filter(([event]) => event === "server.daily_next_unreadable")).toEqual([]);
    } finally {
      warn.mockRestore();
    }
  });

  it("R4691000 sweeps a running server whatever time is kept", async () => {
    vi.useFakeTimers({ now: NOW });
    library.fetch.mockResolvedValue(new Response("{}", { status: 200 }));

    expect(await serverWith(true, keeping(NOW + HOUR_MS)).sweepDaily()).toBe(200);
    expect(sweeps()).toHaveLength(1);
  });

  it("R4691000 a storage that cannot be read wakes the server, as no time kept would", async () => {
    const storage = keeping(NOW + HOUR_MS);
    storage.get.mockImplementation((key: string) =>
      key === DAILY_NEXT_DUE_KEY ? Promise.reject(new Error("storage down")) : Promise.resolve(storage.entries.get(key)),
    );
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      expect(await serverWith(false, storage).sweepDaily()).toBe(200);
      expect(sweeps()).toHaveLength(1);
      expect(warn).toHaveBeenCalledWith("server.daily_next_unreadable", expect.objectContaining({ message: "storage down" }));
    } finally {
      warn.mockRestore();
    }
  });

  it("R4691000 a start forgets the kept time", async () => {
    const storage = keeping(NOW + HOUR_MS);

    await serverWith(false, storage).onStart();

    expect(storage.entries.has(DAILY_NEXT_DUE_KEY)).toBe(false);
  });

  it("R4691000 a start whose forgetting fails says so, and its start still joins the wakes", async () => {
    const storage = keeping(NOW + HOUR_MS);
    storage.delete.mockRejectedValue(new Error("storage down"));
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      await expect(serverWith(false, storage).onStart()).resolves.toBeUndefined();

      expect(warn).toHaveBeenCalledWith("server.daily_next_unforgotten", expect.any(Error));
      expect(wakesOf(storage.entries.get(WAKES_KEY)).map((wake) => wake.kind)).toEqual(["start"]);
    } finally {
      warn.mockRestore();
    }
  });

  it("R4691000 going to sleep, the server is asked its next due time, which is kept, and is then stopped", async () => {
    const storage = keeping();
    library.containerFetch.mockResolvedValue(Response.json({ nextDueAt: NOW + HOUR_MS }));

    await serverWith(true, storage).onActivityExpired();

    expect(library.containerFetch).toHaveBeenCalledWith(
      `http://container${DAILY_NEXT_PATH}`,
      { signal: expect.any(AbortSignal) as unknown },
      SERVER_PORT,
    );
    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: NOW + HOUR_MS });
    expect(library.onActivityExpired).toHaveBeenCalledOnce();
    expect(library.onActivityExpired.mock.invocationCallOrder[0]).toBeGreaterThan(
      library.containerFetch.mock.invocationCallOrder[0]!,
    );
  });

  it("R8413000 a person arriving during the next-due ask keeps the server up: answer kept, timeout renewed, no stop", async () => {
    const storage = keeping();
    const server = serverWith(true, storage);
    library.containerFetch.mockImplementation(() => {
      (server as unknown as { activity: { begin: (cause: "api") => number } }).activity.begin("api");
      return Promise.resolve(Response.json({ nextDueAt: NOW + HOUR_MS }));
    });

    await expect(server.onActivityExpired()).resolves.toBeUndefined();

    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: NOW + HOUR_MS });
    expect(library.onActivityExpired).not.toHaveBeenCalled();
    expect(library.stop).not.toHaveBeenCalled();
    expect(library.renewActivityTimeout).toHaveBeenCalledOnce();
  });

  it("R8413000 a person who came and went before the ask began does not keep the server up", async () => {
    vi.useFakeTimers({ now: NOW });
    try {
      const server = serverWith(true, keeping());
      const activity = (
        server as unknown as { activity: { begin: (cause: "api") => number; end: (id: number) => void } }
      ).activity;
      activity.end(activity.begin("api"));
      vi.setSystemTime(NOW + 1);
      library.containerFetch.mockImplementation(() => Promise.resolve(Response.json({ nextDueAt: NOW + HOUR_MS })));

      await server.onActivityExpired();
    } finally {
      vi.useRealTimers();
    }

    expect(library.onActivityExpired).toHaveBeenCalledOnce();
    expect(library.renewActivityTimeout).not.toHaveBeenCalled();
  });

  it("R4691000 nothing due until a request is kept as null", async () => {
    const storage = keeping();
    library.containerFetch.mockResolvedValue(Response.json({ nextDueAt: null }));

    await serverWith(true, storage).onActivityExpired();

    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: null });
  });

  it("R4691000 an answer that fails or says nothing readable keeps nothing, and the server still stops", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      for (const [answer, said] of [
        [Promise.resolve(new Response("down", { status: 503 })), ["server.daily_next_failed", 503]],
        [Promise.resolve(Response.json({ nextDueAt: "soon" })), ["server.daily_next_unreadable"]],
        [Promise.resolve(new Response("not json")), ["server.daily_next_failed", expect.any(SyntaxError)]],
        [Promise.reject(new Error("gone")), ["server.daily_next_failed", expect.objectContaining({ message: "gone" })]],
      ] as const) {
        library.onActivityExpired.mockClear();
        warn.mockClear();
        library.containerFetch.mockReturnValueOnce(answer);
        const storage = keeping();

        await serverWith(true, storage).onActivityExpired();

        expect(storage.entries.has(DAILY_NEXT_DUE_KEY)).toBe(false);
        expect(library.onActivityExpired).toHaveBeenCalledOnce();
        // R9833000: the summary's ask, next, meets the default mock and says so in its own line.
        const lines = warn.mock.calls.filter(([event]) => event !== "server.summary_failed");
        expect(lines, String(said[0])).toEqual([said]);
      }
    } finally {
      warn.mockRestore();
    }
  });

  it("R4691000 a server that is not running is not asked, and is left to the library", async () => {
    await serverWith(false, keeping()).onActivityExpired();

    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.onActivityExpired).toHaveBeenCalledOnce();
  });

  it("R4691000 nor is one whose context names no container", async () => {
    await expect(serverWithCtx({ storage: keeping() }, SETTINGS).onActivityExpired()).resolves.toBeUndefined();

    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.onActivityExpired).toHaveBeenCalledOnce();
  });

  it("R4691000 the hourly sweep leaves a server whose context names no container asleep while its time is still to come", async () => {
    vi.useFakeTimers({ now: NOW });

    expect(await serverWithCtx({ storage: keeping(NOW + HOUR_MS) }, SETTINGS).sweepDaily()).toBeNull();

    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
  });

  it("R4691000 the ask is bounded by DAILY_NEXT_TIMEOUT_MS", () => {
    expect(DAILY_NEXT_TIMEOUT_MS).toBeLessThanOrEqual(IMAGE_CHECK_TIMEOUT_MS);
  });

  it("#7765 a wake only the sweep caused stops once the sweep answers and keeps the next due time", async () => {
    const now = Date.now();
    const container = { running: false };
    const storage = keeping();
    library.startAndWaitForPorts.mockImplementation(() => {
      container.running = true;
      return Promise.resolve();
    });
    library.fetch.mockResolvedValue(new Response("swept", { status: 200 }));
    library.containerFetch.mockResolvedValue(Response.json({ nextDueAt: now + HOUR_MS }));

    expect(await serverWithCtx({ container, storage }, SETTINGS).sweepDaily()).toBe(200);
    await settled();

    expect(library.stop).toHaveBeenCalledTimes(1);
    expect(library.containerFetch).toHaveBeenCalledWith(
      `http://container${DAILY_NEXT_PATH}`,
      { signal: expect.any(AbortSignal) as unknown },
      SERVER_PORT,
    );
    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: now + HOUR_MS });
  });

  it("#7765 a wake that also served a request stays up: no stop, no next-due keep", async () => {
    const container = { running: false };
    const storage = keeping();
    library.startAndWaitForPorts.mockImplementation(() => {
      container.running = true;
      return Promise.resolve();
    });
    let answerSweep!: (answer: Response) => void;
    library.fetch.mockImplementationOnce(
      () =>
        new Promise<Response>((resolve) => {
          answerSweep = resolve;
        }),
    );
    const server = serverWithCtx({ container, storage }, SETTINGS);

    const sweeping = server.sweepDaily();
    // The sweep reaches the library only after the settings digest (real async crypto): wait for it, not a fixed number of ticks.
    await vi.waitFor(() => {
      expect(answerSweep).toBeTypeOf("function");
    });
    // A request arrives while the sweep is in flight; its answer stays unread, so it counts open.
    const person = watched("figures");
    library.containerFetch.mockResolvedValueOnce(person.answer);
    const pending = server.containerFetch("http://container/api/catalog", SERVER_PORT);
    await settled();

    answerSweep(new Response("swept", { status: 200 }));
    expect(await sweeping).toBe(200);
    await settled();

    expect(library.stop).not.toHaveBeenCalled();
    expect(container.running).toBe(true);
    expect(person.ended()).toBe("open");
    expect(storage.entries.has(DAILY_NEXT_DUE_KEY)).toBe(false);
    await (await pending).body?.cancel();
  });

  it("#7765 a person arriving during the next-due keep stays up: kept, no stop", async () => {
    const now = Date.now();
    const container = { running: false };
    const storage = keeping();
    library.startAndWaitForPorts.mockImplementation(() => {
      container.running = true;
      return Promise.resolve();
    });
    library.fetch.mockResolvedValue(new Response("swept", { status: 200 }));
    const server = serverWithCtx({ container, storage }, SETTINGS);
    // The keep is a container round-trip: a person begins mid-keep, before it answers.
    library.containerFetch.mockImplementation(() => {
      (server as unknown as { activity: { begin: (cause: "api") => number } }).activity.begin("api");
      return Promise.resolve(Response.json({ nextDueAt: now + HOUR_MS }));
    });

    expect(await server.sweepDaily()).toBe(200);
    await settled();

    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: now + HOUR_MS });
    expect(library.stop).not.toHaveBeenCalled();
    expect(container.running).toBe(true);
  });

  it("#7765 a running server is swept as before: no stop and the kept time is left alone", async () => {
    const due = Date.now() + HOUR_MS;
    const storage = keeping(due);
    library.fetch.mockResolvedValue(new Response("swept", { status: 200 }));

    expect(await serverWith(true, storage).sweepDaily()).toBe(200);

    expect(library.stop).not.toHaveBeenCalled();
    expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: due });
  });
});

describe("#9892 the stale-stats refresh is no person's visit", () => {
  const HOUR_MS = 3_600_000;

  beforeEach(resetLibrary);

  /** The object's person bookkeeping, which its types call private. */
  function personOf(server: Server): {
    personSince: (at: number) => boolean;
    personArrivedSince: (at: number) => boolean;
  } {
    return (
      server as unknown as {
        activity: {
          personSince: (at: number) => boolean;
          personArrivedSince: (at: number) => boolean;
        };
      }
    ).activity;
  }

  /** `SETTINGS`' fingerprint and, when given, the kept due time. */
  function keepingNextDue(at?: number | null) {
    const storage = memoryStorage();
    if (at !== undefined) storage.entries.set(DAILY_NEXT_DUE_KEY, { at });
    return storage;
  }

  function renewedCauses(log: { mock: { calls: unknown[][] } }): unknown[] {
    return log.mock.calls
      .filter(([event]) => event === "server.activity.renewed")
      .map(([, fields]) => (fields as { cause: unknown }).cause);
  }

  it("#9892 a stale-stats refresh counts nothing: no visit, no api renewal", async () => {
    library.fetch.mockResolvedValue(new Response("figures", { headers: { "Cache-Control": "public, max-age=300" } }));
    const log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    try {
      const server = serverWith(true);
      const since = Date.now();

      const answer = await server.fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"), "refresh");
      expect(await answer?.text()).toBe("figures");
      await settled();

      expect((await server.awake()).lastRequestAt).toBeNull();
      expect(personOf(server).personSince(since)).toBe(false);
      expect(personOf(server).personArrivedSince(since)).toBe(false);

      server.renewActivityTimeout();
      const causes = renewedCauses(log);
      expect(causes.length).toBeGreaterThan(0);
      for (const cause of causes) expect(cause).not.toBe("api");
    } finally {
      log.mockRestore();
    }
  });

  it("#9892 real /api and /ws traffic still counts and still renews", async () => {
    const log = vi.spyOn(console, "log").mockImplementation(() => undefined);
    try {
      const server = serverWith(true);
      const since = Date.now();

      // Inbound /api traffic stamps the last request and counts as a visit.
      const answer = await server.fetch(new Request("https://jackioh.com/api/catalog"));
      expect(answer).toBe(LISTENING);
      expect((await server.awake()).lastRequestAt).not.toBeNull();
      expect(personOf(server).personSince(since)).toBe(true);

      // An open /api request renews under `api`.
      const api = watched("figures");
      library.containerFetch.mockResolvedValue(api.answer);
      const pendingApi = await server.containerFetch("http://container/api/catalog", {}, SERVER_PORT);
      server.renewActivityTimeout();
      expect(renewedCauses(log).at(-1)).toBe("api");
      await pendingApi.body?.cancel();

      // A socket's traffic renews under its `ws/…` cause.
      const socket = watched("view");
      library.containerFetch.mockResolvedValue(socket.answer);
      const pendingSocket = await server.containerFetch("http://container/ws/match/abc", {}, SERVER_PORT);
      server.renewActivityTimeout();
      expect(renewedCauses(log).at(-1)).toBe("ws/match");
      await pendingSocket.body?.cancel();
    } finally {
      log.mockRestore();
    }
  });

  it("#9892 a sweep-only wake with only a refresh mid-sweep still stops", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      const now = Date.now();
      const container = { running: false };
      const storage = keepingNextDue();
      library.startAndWaitForPorts.mockImplementation(() => {
        container.running = true;
        return Promise.resolve();
      });
      let answerSweep!: (answer: Response) => void;
      library.fetch.mockImplementation((request: Request) => {
        if (new URL(request.url).pathname === DAILY_SWEEP_PATH) {
          return new Promise<Response>((resolve) => {
            answerSweep = resolve;
          });
        }
        return Promise.resolve(new Response("figures", { headers: { "Cache-Control": "public, max-age=300" } }));
      });
      library.containerFetch.mockImplementation((url) =>
        String(url) === `http://container${DAILY_NEXT_PATH}`
          ? Promise.resolve(Response.json({ nextDueAt: now + HOUR_MS }))
          : Promise.resolve(new Response(null, { headers: { "x-deployed-commit": COMMIT } })),
      );
      const server = serverWithCtx({ container, storage }, SETTINGS);

      const sweeping = server.sweepDaily();
      // The sweep reaches the library only after the settings digest (real async crypto).
      await vi.waitFor(() => {
        expect(answerSweep).toBeTypeOf("function");
      });
      // A background refresh lands mid-sweep: the Worker's own cause, never a person's visit.
      const refreshed = await server.fetchIfAwake(new Request("https://jackioh.com/api/stats/cards?mode=all"), "refresh");
      expect(await refreshed?.text()).toBe("figures");

      answerSweep(new Response("swept", { status: 200 }));
      expect(await sweeping).toBe(200);
      await settled();

      expect(library.stop).toHaveBeenCalledTimes(1);
      expect(storage.entries.get(DAILY_NEXT_DUE_KEY)).toEqual({ at: now + HOUR_MS });
    } finally {
      warn.mockRestore();
    }
  });
});

/** #3618, with the alert's services faked (network.fake.ts). */
describe("#3618 server.unreachable", () => {
  const T0 = Date.parse("2026-11-15T03:00:00Z");
  const TITLE = "Patch: alert server.unreachable on jackioh.com";
  const ENV = {
    DEPLOYED_COMMIT: COMMIT,
    PUBLIC_ORIGINS: "https://jackioh.com",
    CREATE_ISSUES_TOKEN: "ghp_token",
    ALERT_RESEND_API_KEY: "re_key",
    ALERT_EMAILS: "owner@example.com",
  };

  let network: FakeNetwork;

  /** Map-backed storage several can share (a restart), and the promises given `waitUntil`. */
  function alerting(env: Record<string, string> = ENV, storage = new Map<string, unknown>()) {
    const waiting: Promise<unknown>[] = [];
    const ctx = {
      container: { running: false },
      waitUntil: vi.fn((promise: Promise<unknown>) => {
        waiting.push(promise);
      }),
      storage: {
        get: vi.fn((key: string) => Promise.resolve(storage.get(key))),
        put: vi.fn((key: string, value: unknown) => {
          storage.set(key, value);
          return Promise.resolve();
        }),
      },
    };
    const server = serverWithCtx(ctx, env);
    return { server, ctx, storage, settled: () => Promise.all(waiting.splice(0)) };
  }

  /** One request to a server whose start fails, then what it told. */
  async function failingRequest(handle: ReturnType<typeof alerting>): Promise<Response> {
    const answer = await handle.server.fetch(request());
    await handle.settled();
    return answer;
  }

  beforeEach(() => {
    resetLibrary();
    library.startAndWaitForPorts.mockRejectedValue(new Error("the container failed to start"));
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(T0);
    network = new FakeNetwork();
    vi.stubGlobal("fetch", network.fetch);
    for (const level of ["info", "warn", "error"] as const) vi.spyOn(console, level).mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  describe("from a request", () => {
    it("opens one issue and sends one email for a boot loop, and every request still gets the library's answer", async () => {
      const handle = alerting();
      const refused = new Response("Failed to start container", { status: 500 });
      library.fetch.mockResolvedValue(refused);

      expect(await handle.server.fetch(request())).toBe(refused);
      expect(await handle.server.fetch(request())).toBe(refused);
      expect(await handle.server.fetch(request())).toBe(refused);
      await handle.settled();

      expect(network.to("search")).toHaveLength(1);
      expect(network.to("create")).toHaveLength(1);
      expect(network.to("create")[0]?.body?.title).toBe(TITLE);
      expect(network.to("comment")).toHaveLength(0);
      expect(network.to("email")).toHaveLength(1);
      expect(network.to("email")[0]?.body?.text).toContain("cause: start");
      expect(network.to("email")[0]?.body?.text).toContain("message: the container failed to start");
      expect(network.to("email")[0]?.headers["idempotency-key"]).toBe(
        `jackioh-alert/jackioh.com/server.unreachable/${FakeNetwork.issueUrl(1)}`,
      );
    });

    it("tells nothing again within the window", async () => {
      const handle = alerting();
      await failingRequest(handle);
      network.calls.length = 0;

      vi.setSystemTime(T0 + ALERT_WINDOW_MS - 1_000);
      await failingRequest(handle);

      expect(network.calls).toHaveLength(0);
    });

    it("comments, with no email, once an issue is open and the window has passed", async () => {
      const handle = alerting();
      await failingRequest(handle);
      network.calls.length = 0;
      network.openIssues = [
        { number: 1, title: TITLE, html_url: FakeNetwork.issueUrl(1), user: { login: FakeNetwork.TOKEN_LOGIN } },
      ];

      vi.setSystemTime(T0 + ALERT_WINDOW_MS);
      await failingRequest(handle);

      expect(network.to("comment")).toHaveLength(1);
      expect(network.to("comment")[0]?.url.pathname).toBe("/repos/Jlore-Studios/JackiOh/issues/1/comments");
      expect(network.to("create")).toHaveLength(0);
      expect(network.to("email")).toHaveLength(0);
    });

    it("opens a new issue and emails again once the issue is closed", async () => {
      const handle = alerting();
      await failingRequest(handle);
      network.calls.length = 0;

      vi.setSystemTime(T0 + ALERT_WINDOW_MS);
      await failingRequest(handle);

      expect(network.to("create")).toHaveLength(1);
      expect(network.to("email")).toHaveLength(1);
      expect(network.to("email")[0]?.headers["idempotency-key"]).toBe(
        `jackioh-alert/jackioh.com/server.unreachable/${FakeNetwork.issueUrl(2)}`,
      );
    });

    it("keeps when it told in the object's storage, under a key of its own", async () => {
      const handle = alerting();
      await failingRequest(handle);

      expect(handle.storage.get(TOLD_AT_KEY)).toBe(T0);
      expect(TOLD_AT_KEY).toBe("jackioh:server.unreachable:toldAt");
      // #4118: the start's settings are kept in the same storage, under a key of their own.
      expect(handle.ctx.storage.put.mock.calls.filter(([key]) => key === TOLD_AT_KEY)).toHaveLength(1);
    });

    it("remembers across a restart: a new object on the same storage tells nothing inside the window", async () => {
      const first = alerting();
      await failingRequest(first);
      network.calls.length = 0;

      vi.setSystemTime(T0 + 60_000);
      await failingRequest(alerting(ENV, first.storage));

      expect(network.calls).toHaveLength(0);
    });

    it("tells again after a restart once the window has passed", async () => {
      const first = alerting();
      await failingRequest(first);
      network.calls.length = 0;

      vi.setSystemTime(T0 + ALERT_WINDOW_MS);
      await failingRequest(alerting(ENV, first.storage));

      expect(network.to("create")).toHaveLength(1);
    });

    it("makes one notice for requests that fail together", async () => {
      const handle = alerting();

      await Promise.all([handle.server.fetch(request()), handle.server.fetch(request())]);
      await handle.settled();

      expect(network.to("create")).toHaveLength(1);
      expect(network.to("email")).toHaveLength(1);
      expect(handle.ctx.storage.get.mock.calls.filter(([key]) => key === TOLD_AT_KEY)).toHaveLength(1);
    });

    it("sends from waitUntil, never while the request waits", async () => {
      vi.stubGlobal("fetch", () => new Promise<Response>(() => undefined));
      const handle = alerting();

      const answer = await handle.server.fetch(request());

      expect(answer).toBe(LISTENING);
      expect(handle.ctx.waitUntil).toHaveBeenCalledOnce();
    });

    it("is not raised for a client that hung up", async () => {
      const handle = alerting();

      await handle.server.fetch(new Request("https://jackioh.com/api/catalog", { signal: AbortSignal.abort() }));

      expect(handle.ctx.waitUntil).not.toHaveBeenCalled();
      expect(network.calls).toHaveLength(0);
    });

    it("says nothing for a start that succeeds", async () => {
      library.startAndWaitForPorts.mockResolvedValue();
      const handle = alerting();

      await failingRequest(handle);

      expect(handle.ctx.waitUntil).not.toHaveBeenCalled();
      expect(network.calls).toHaveLength(0);
    });

    it("says nothing with no token and no email key, and keeps no time", async () => {
      const handle = alerting({ DEPLOYED_COMMIT: COMMIT });

      await failingRequest(handle);

      expect(network.calls).toHaveLength(0);
      expect(handle.ctx.storage.get).not.toHaveBeenCalled();
      expect(handle.storage.has(TOLD_AT_KEY)).toBe(false);
    });

    it("falls back to the day's one email when GitHub fails", async () => {
      network.status.create = 500;
      const handle = alerting();

      await failingRequest(handle);

      expect(network.to("email")).toHaveLength(1);
      expect(network.to("email")[0]?.headers["idempotency-key"]).toBe(
        "jackioh-alert/jackioh.com/server.unreachable/2026-11-15",
      );
    });

    it("tells what it can when the object's storage fails", async () => {
      const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
      const handle = alerting();
      handle.ctx.storage.get.mockRejectedValue(new Error("storage down"));
      handle.ctx.storage.put.mockRejectedValue(new Error("storage down"));

      await failingRequest(handle);

      expect(network.to("create")).toHaveLength(1);
      expect(warn).toHaveBeenCalledWith("server.alert_state_unreadable", expect.any(Error));
      expect(warn).toHaveBeenCalledWith("server.alert_state_unwritten", expect.any(Error));
    });

    it("never rejects, even when telling fails outright", async () => {
      const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
      vi.stubGlobal("fetch", () => {
        throw new Error("fetch is gone");
      });
      const handle = alerting();

      await expect(failingRequest(handle)).resolves.toBe(LISTENING);

      expect(error).toHaveBeenCalledWith("alert.issue.failed", "fetch is gone");
    });

    it("never rejects when the object's storage throws outright, and says the alert failed", async () => {
      const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
      const handle = alerting();
      handle.ctx.storage.get.mockImplementation(() => {
        throw new Error("storage gone");
      });

      await expect(handle.server.tellUnreachable({ cause: "start", message: "boom" })).resolves.toBeUndefined();

      expect(error).toHaveBeenCalledWith("server.alert_failed", expect.objectContaining({ message: "storage gone" }));
      expect(network.calls).toHaveLength(0);
    });

    it("tells a failure that is no Error by its text", async () => {
      library.startAndWaitForPorts.mockRejectedValue("no container");
      const handle = alerting();

      await failingRequest(handle);

      expect(network.to("email")[0]?.body?.text).toContain("message: no container");
    });
  });

  describe("#6323 a rollout's gap", () => {
    const ROLLOUT = new Error("Runtime signalled the container to exit due to a new version rollout: 0");

    /** The old object hears the rollout; the new one shares its storage. */
    async function afterRollout(): Promise<ReturnType<typeof alerting>> {
      const old = alerting();
      await expect(old.server.onError(ROLLOUT)).rejects.toBe(ROLLOUT);
      return alerting(ENV, old.storage);
    }

    it("keeps when the runtime stopped the container for a rollout, and still hands the error to the library", async () => {
      const handle = alerting();

      await expect(handle.server.onError(ROLLOUT)).rejects.toBe(ROLLOUT);

      expect(handle.storage.get(ROLLOUT_AT_KEY)).toBe(T0);
      expect(library.onError).toHaveBeenCalledExactlyOnceWith(ROLLOUT);
    });

    it("keeps nothing for any other container error", async () => {
      const handle = alerting();
      const crash = new Error("Container exited before we could determine the container health, exit code: 1");

      await expect(handle.server.onError(crash)).rejects.toBe(crash);

      expect(handle.storage.has(ROLLOUT_AT_KEY)).toBe(false);
    });

    it("tells nobody of a start that fails inside the grace, and claims no notice", async () => {
      const handle = await afterRollout();
      vi.setSystemTime(T0 + ROLLOUT_GRACE_MS - 1_000);

      await failingRequest(handle);

      expect(network.calls).toHaveLength(0);
      expect(handle.storage.has(TOLD_AT_KEY)).toBe(false);
      expect(vi.mocked(console.warn)).toHaveBeenCalledWith("server.alert_held", { cause: "start", reason: "rollout" });
    });

    it("tells of a start still failing once the grace has passed", async () => {
      const handle = await afterRollout();
      vi.setSystemTime(T0 + ROLLOUT_GRACE_MS);

      await failingRequest(handle);

      expect(network.to("create")).toHaveLength(1);
      expect(network.to("email")).toHaveLength(1);
    });

    it("holds the daily check's notice too, which comes in by the same call", async () => {
      const handle = await afterRollout();

      await handle.server.tellUnreachable({ cause: "readyz", message: "503" });

      expect(network.calls).toHaveLength(0);
      expect(vi.mocked(console.warn)).toHaveBeenCalledWith("server.alert_held", { cause: "readyz", reason: "rollout" });
    });

    it("names an unknown cause when the held notice came with none", async () => {
      const handle = await afterRollout();

      await handle.server.tellUnreachable({ message: "503" });

      expect(vi.mocked(console.warn)).toHaveBeenCalledWith("server.alert_held", { cause: "unknown", reason: "rollout" });
    });

    it("tells when the rollout's time cannot be read", async () => {
      const handle = await afterRollout();
      const read = handle.ctx.storage.get.getMockImplementation();
      const down = new Error("storage down");
      handle.ctx.storage.get.mockImplementation((key: string) =>
        key === ROLLOUT_AT_KEY ? Promise.reject(down) : (read?.(key) ?? Promise.resolve(undefined)),
      );

      await failingRequest(handle);

      expect(network.to("create")).toHaveLength(1);
      expect(vi.mocked(console.warn)).toHaveBeenCalledWith("server.rollout_unreadable", down);
    });
  });

  describe("from the daily cron", () => {
    function cronEnv(fetch: () => Promise<Response>) {
      const tellUnreachable = vi.fn(() => Promise.resolve());
      const env = {
        SERVER: {
          idFromName: vi.fn((name: string) => name),
          // R4691000: the hourly sweep goes through `sweepDaily`.
          get: vi.fn((_id: string) => ({ fetch, tellUnreachable, sweepDaily: async () => (await fetch()).status })),
        },
      } as unknown as Env;
      const waitUntil = vi.fn();
      return { env, tellUnreachable, waitUntil, ctx: { waitUntil } as unknown as ExecutionContext };
    }
    const daily = {} as Parameters<typeof worker.scheduled>[0];

    it("alerts when /readyz answers an error, from waitUntil, and still fails the run", async () => {
      const { env, tellUnreachable, waitUntil, ctx } = cronEnv(() => Promise.resolve(new Response("no", { status: 500 })));

      await expect(worker.scheduled(daily, env, ctx)).rejects.toThrow("the server's /readyz answered 500");

      expect(tellUnreachable).toHaveBeenCalledExactlyOnceWith({
        cause: "readyz",
        message: "the server's /readyz answered 500",
      });
      expect(waitUntil).toHaveBeenCalledOnce();
      expect(waitUntil).toHaveBeenCalledWith(tellUnreachable.mock.results[0]?.value);
    });

    it("alerts when the server cannot be reached, and fails the run", async () => {
      const { env, tellUnreachable, waitUntil, ctx } = cronEnv(() => Promise.reject(new Error("container never started")));

      await expect(worker.scheduled(daily, env, ctx)).rejects.toThrow(
        "the server's /readyz failed: container never started",
      );

      expect(tellUnreachable).toHaveBeenCalledExactlyOnceWith({
        cause: "readyz",
        message: "the server's /readyz failed: container never started",
      });
      expect(waitUntil).toHaveBeenCalledOnce();
    });

    it("names a failure that is no Error by its text", async () => {
      const { env, tellUnreachable, ctx } = cronEnv(() => Promise.reject("gone"));

      await expect(worker.scheduled(daily, env, ctx)).rejects.toThrow("the server's /readyz failed: gone");

      expect(tellUnreachable).toHaveBeenCalledOnce();
    });

    it("says nothing when /readyz answers", async () => {
      const { env, tellUnreachable, waitUntil, ctx } = cronEnv(() => Promise.resolve(new Response("ready")));

      await worker.scheduled(daily, env, ctx);

      expect(tellUnreachable).not.toHaveBeenCalled();
      expect(waitUntil).not.toHaveBeenCalled();
    });

    it("does not alert for the hourly sweep that fails", async () => {
      const { env, tellUnreachable, waitUntil, ctx } = cronEnv(() => Promise.resolve(new Response("no", { status: 500 })));

      await expect(
        worker.scheduled({ cron: DAILY_SWEEP_CRON } as Parameters<typeof worker.scheduled>[0], env, ctx),
      ).rejects.toThrow("the server's /daily-sweep answered 500");

      expect(tellUnreachable).not.toHaveBeenCalled();
      expect(waitUntil).not.toHaveBeenCalled();
    });

    it("tells people through the object the request path uses, so the two share one window", async () => {
      // The cron's stub is the Durable Object itself.
      const handle = alerting();
      const { env, waitUntil, ctx } = cronEnv(() => Promise.resolve(new Response("no", { status: 500 })));
      (env.SERVER.get as unknown as ReturnType<typeof vi.fn>).mockReturnValue({
        fetch: () => Promise.resolve(new Response("no", { status: 500 })),
        tellUnreachable: (fields: Record<string, string>) => handle.server.tellUnreachable(fields),
      });

      await expect(worker.scheduled(daily, env, ctx)).rejects.toThrow();
      await Promise.all(waitUntil.mock.calls.map(([promise]) => promise as Promise<unknown>));
      await failingRequest(handle);

      expect(network.to("create")).toHaveLength(1);
      expect(network.to("email")).toHaveLength(1);
      expect(network.to("email")[0]?.body?.text).toContain("cause: readyz");
    });
  });
});

describe("#3183 the engine's compressed module", () => {
  it("is served from the web build's files with its Content-Encoding, and never wakes the server", async () => {
    const assets = { fetch: vi.fn(() => Promise.resolve(new Response("stored brotli bytes"))) };
    const env = { ASSETS: assets, SERVER: { idFromName: vi.fn(), get: vi.fn() } };
    // A real request carries Cloudflare's `cf`; a test's has none.
    const path = new Request("https://jackioh.com/assets/jackioh_wasm_bg.wasm-BIXTgzSO.br") as Parameters<typeof worker.fetch>[0];
    const served = await worker.fetch(path, env as unknown as Env, REQUEST_CTX);
    expect(assets.fetch).toHaveBeenCalledWith(path);
    expect(env.SERVER.get).not.toHaveBeenCalled();
    expect(served.headers.get("Content-Encoding")).toBe("br");
    expect(served.headers.get("Content-Type")).toBe("application/wasm");
    expect(await served.text()).toBe("stored brotli bytes");
  });
});

describe("#9590 a file under the folders kept a year", () => {
  beforeEach(() => {
    resetLibrary();
  });

  const YEAR = "public, max-age=31536000, immutable";
  const CSP = "default-src 'self'";
  const FOLDERS = ["/assets/index-abc.js", "/fonts/a-5.0.0-latin.woff2", "/audio/music/x.mp3?v=abc"];

  function filesEnv(answer: () => Response) {
    const assets = { fetch: vi.fn((_request: Request) => Promise.resolve(answer())) };
    const env = { ASSETS: assets, SERVER: { idFromName: vi.fn(), get: vi.fn() } };
    return { assets, env: env as unknown as Env, server: env.SERVER };
  }

  it("#9590 a missing file under /assets/, /fonts/ or /audio/ answers 404 with no-store, the compressed module among them, and never wakes the server", async () => {
    // The asset Worker's 404 page, which `_headers` gives the folder's year.
    const { env, server } = filesEnv(
      () => new Response("the 404 page", { status: 404, headers: { "Cache-Control": YEAR, "Content-Security-Policy": CSP } }),
    );

    for (const path of [...FOLDERS, "/assets/jackioh_wasm_bg.wasm-BIXTgzSO.br"]) {
      const answer = await worker.fetch(new Request(`https://jackioh.com${path}`), env, REQUEST_CTX);
      expect(answer.status, path).toBe(404);
      expect(answer.headers.get("Cache-Control"), path).toBe("no-store");
      expect(answer.headers.get("Content-Security-Policy"), path).toBe(CSP);
      expect(answer.headers.get("Content-Encoding"), path).toBeNull();
      expect(await answer.text(), path).toBe("the 404 page");
    }
    expect(server.get).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
  });

  it("#9590 a file that exists keeps its year", async () => {
    for (const path of FOLDERS) {
      const stored = new Response("the file", { headers: { "Cache-Control": YEAR } });
      const { assets, env, server } = filesEnv(() => stored);
      const asked = new Request(`https://jackioh.com${path}`) as Parameters<typeof worker.fetch>[0];

      const answer = await worker.fetch(asked, env, REQUEST_CTX);

      // The very answer `ASSETS` gave, so its encoding and ETag stand.
      expect(answer, path).toBe(stored);
      expect(assets.fetch, path).toHaveBeenCalledExactlyOnceWith(asked);
      expect(server.get, path).not.toHaveBeenCalled();
    }
  });
});

describe("R10195000 the painted card art", () => {
  const KEY = "core-002.0123456789abcdef.webp";

  function artEnv(bucket: { get: ReturnType<typeof vi.fn> } | undefined) {
    const server = { idFromName: vi.fn(), get: vi.fn() };
    const assets = { fetch: vi.fn() };
    return { env: { ASSETS: assets, SERVER: server, ART: bucket } as unknown as Env, server, assets };
  }

  it("R10195000 a picture in the bucket is served for a year, and neither the build's files nor the server is asked", async () => {
    const get = vi.fn((_key: string) => Promise.resolve({ body: "the picture", httpEtag: '"abc"' }));
    const { env, server, assets } = artEnv({ get });

    const answer = await worker.fetch(new Request(`https://jackioh.com/art/${KEY}`), env, REQUEST_CTX);

    expect(get).toHaveBeenCalledExactlyOnceWith(KEY);
    expect(answer.status).toBe(200);
    expect(answer.headers.get("Content-Type")).toBe("image/webp");
    expect(answer.headers.get("Cache-Control")).toBe("public, max-age=31536000, immutable");
    expect(answer.headers.get("ETag")).toBe('"abc"');
    expect(answer.headers.get("X-Content-Type-Options")).toBe("nosniff");
    expect(await answer.text()).toBe("the picture");
    const head = await worker.fetch(new Request(`https://jackioh.com/art/${KEY}`, { method: "HEAD" }), env, REQUEST_CTX);
    expect(head.status).toBe(200);
    expect(await head.text()).toBe("");
    expect(server.get).not.toHaveBeenCalled();
    expect(assets.fetch).not.toHaveBeenCalled();
  });

  it("R10195000 no bucket bound, no such object, no name or a write is a 404 no browser keeps", async () => {
    const missing = vi.fn(() => Promise.resolve(null));
    const found = vi.fn(() => Promise.resolve({ body: "the picture", httpEtag: '"abc"' }));
    const cases: [string, ReturnType<typeof vi.fn> | undefined, string][] = [
      [KEY, undefined, "GET"],
      [KEY, missing, "GET"],
      ["", found, "GET"],
      [KEY, found, "POST"],
    ];
    for (const [key, get, method] of cases) {
      const { env, server } = artEnv(get === undefined ? undefined : { get });
      const answer = await worker.fetch(new Request(`https://jackioh.com/art/${key}`, { method }), env, REQUEST_CTX);
      expect(answer.status, `${method} ${key}`).toBe(404);
      expect(answer.headers.get("Cache-Control"), `${method} ${key}`).toBe("no-store");
      expect(server.get).not.toHaveBeenCalled();
    }
    expect(missing).toHaveBeenCalledOnce();
    expect(found).not.toHaveBeenCalled();
  });
});

describe("#6022 whether the server is awake, asked without waking it", () => {
  beforeEach(() => {
    resetLibrary();
  });

  const WAKES: Wake[] = [
    { kind: "stop", at: 2_000 },
    { kind: "start", at: 1_000 },
  ];

  /** The `Server` itself behind the namespace, so the test sees what the object did. */
  function awakeEnv(object: Server): { env: Env; get: ReturnType<typeof vi.fn> } {
    const get = vi.fn((_id: string) => object);
    const env = { ...SETTINGS, ASSETS: { fetch: vi.fn() }, SERVER: { idFromName: vi.fn((name: string) => name), get } };
    return { env: env as unknown as Env, get };
  }

  function admin(env: Env): Admin {
    return new Admin(REQUEST_CTX as unknown as ConstructorParameters<typeof Admin>[0], env);
  }

  /** The library's own timer and count, which its types call private. */
  function withClock(object: Server, sleepAfterMs: number, inflightRequests: number): Server {
    Object.assign(object, { sleepAfterMs, inflightRequests });
    return object;
  }

  it("through the binding answers running: false, and the fake container is never started nor fetched", async () => {
    const storage = memoryStorage(new Map<string, unknown>([[WAKES_KEY, WAKES]]));
    const { env } = awakeEnv(serverWith(false, storage));

    const answer = await admin(env).fetch(new Request(`https://admin.internal${AWAKE_PATH}`));

    expect(answer.status).toBe(200);
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(answer.headers.get(name)).toBe(value);
    expect((await answer.json()) as AwakeReport).toEqual({
      running: false,
      startedAt: null,
      lastRequestAt: null,
      sleepsAt: null,
      inFlight: null,
      deployedCommit: COMMIT,
      wakes: WAKES,
    });
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
    expect(storage.put).not.toHaveBeenCalled();
  });

  it.each(["https://jackioh.com", "https://staging.jackioh.com", "https://jackioh.example.workers.dev"])(
    "on the public hostname %s answers 404 and never asks the object",
    async (origin) => {
      const { env, get } = awakeEnv(serverWith(false));

      const answer = await worker.fetch(new Request(`${origin}${AWAKE_PATH}`), env, REQUEST_CTX);

      expect(answer.status).toBe(404);
      expect(answer.headers.get("X-Content-Type-Options")).toBe("nosniff");
      expect(answer.headers.get("Cache-Control")).toBe("no-store");
      expect(get).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    },
  );

  it("through the binding answers any other method 405, without asking the object", async () => {
    const { env, get } = awakeEnv(serverWith(false));

    const answer = await admin(env).fetch(new Request(`https://admin.internal${AWAKE_PATH}`, { method: "POST" }));

    expect(answer.status).toBe(405);
    expect(await answer.text()).toBe("Method not allowed");
    expect(answer.headers.get("Allow")).toBe("GET");
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(answer.headers.get(name)).toBe(value);
    expect(get).not.toHaveBeenCalled();
  });

  it("R6003000 through the binding the awake route passes the route gate, and an unrouted path is still refused there", async () => {
    const { env, get } = awakeEnv(serverWith(false));

    // `AWAKE_PATH` is no server route (serverRoutes.ts), so it is answered before the gate, never refused by it.
    expect((await admin(env).fetch(new Request(`https://admin.internal${AWAKE_PATH}`))).status).toBe(200);
    get.mockClear();

    for (const path of ["/api/.env", "/api/admin/nope"]) {
      const answer = await admin(env).fetch(new Request(`https://admin.internal${path}`));
      expect(answer.status, path).toBe(404);
    }
    expect(get).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
  });

  it("through the binding hands a dashboard route to the server, which the public entrypoint answers 404", async () => {
    const { env, get } = awakeEnv(serverWith(true));
    const headers = { "CF-Connecting-IP": "203.0.113.9" };

    const refused = await worker.fetch(new Request("https://jackioh.com/api/admin/me", { headers }), env, REQUEST_CTX);
    expect(refused.status).toBe(404);
    expect(get).not.toHaveBeenCalled();
    expect(library.fetch).not.toHaveBeenCalled();

    const answer = await admin(env).fetch(new Request("https://admin.internal/api/admin/me", { headers }));

    expect(answer).toBe(LISTENING);
    expect(library.fetch).toHaveBeenCalledOnce();
    expect(library.fetch.mock.calls[0]?.[0].headers.get("X-Forwarded-For")).toBe("203.0.113.9");
  });

  /** Every dashboard route the server holds, as a request would name it. */
  const DASHBOARD_ROUTES = SERVER_ROUTE_TABLE.filter(([, pattern]) => pattern.startsWith(ADMIN_PREFIX)).map(
    ([method, pattern]) => [method, pattern.replace(/:[^/]+/gu, "x1")] as const,
  );

  it("knows the dashboard's routes: the server holds more than the awake route under the prefix", () => {
    expect(AWAKE_PATH.startsWith(ADMIN_PREFIX)).toBe(true);
    expect(DASHBOARD_ROUTES).toContainEqual(["GET", "/api/admin/me"]);
    expect(DASHBOARD_ROUTES).toContainEqual(["PUT", "/api/admin/rating"]);
    expect(DASHBOARD_ROUTES).toContainEqual(["GET", "/api/admin/matches/x1"]);
    expect(DASHBOARD_ROUTES).toContainEqual(["POST", "/api/admin/news"]);
  });

  it.each(["https://jackioh.com", "https://www.jackioh.com", "https://staging.jackioh.com", "https://jackioh.example.workers.dev"])(
    "on the public hostname %s answers every dashboard route 404, a preflight included, and never asks the object",
    async (origin) => {
      const { env, get } = awakeEnv(serverWith(true));

      for (const [method, path] of DASHBOARD_ROUTES) {
        const answer = await worker.fetch(new Request(`${origin}${path}`, { method }), env, REQUEST_CTX);
        expect(answer.status, `${method} ${path}`).toBe(404);
        for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(answer.headers.get(name), name).toBe(value);

        const preflight = await worker.fetch(
          new Request(`${origin}${path}`, { method: "OPTIONS", headers: { "Access-Control-Request-Method": method } }),
          env,
          REQUEST_CTX,
        );
        expect(preflight.status, `OPTIONS ${path}`).toBe(404);
      }
      expect(get).not.toHaveBeenCalled();
      expect(library.fetch).not.toHaveBeenCalled();
      expect(library.containerFetch).not.toHaveBeenCalled();
      expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
    },
  );

  it("through the binding hands every dashboard route to the server", async () => {
    const { env } = awakeEnv(serverWith(true));

    for (const [method, path] of DASHBOARD_ROUTES) {
      const answer = await admin(env).fetch(new Request(`https://admin.internal${path}`, { method }));
      expect(answer, `${method} ${path}`).toBe(LISTENING);
    }

    const reached = library.fetch.mock.calls.map(([sent]) => `${sent.method} ${new URL(sent.url).pathname}`);
    expect(reached).toEqual(DASHBOARD_ROUTES.map(([method, path]) => `${method} ${path}`));
  });

  it("on the public hostname still hands the site's own routes to the server, /api/dev/* among them (the web's Dev tools)", async () => {
    const { env } = awakeEnv(serverWith(true));

    for (const [method, path] of [
      ["GET", "/api/auth/me"],
      ["POST", "/api/dev/jlore"],
    ] as const) {
      const answer = await worker.fetch(new Request(`https://jackioh.com${path}`, { method }), env, REQUEST_CTX);
      expect(answer, `${method} ${path}`).toBe(LISTENING);
    }
    expect(library.fetch).toHaveBeenCalledTimes(2);
  });

  it("a running server: its last start, its last request, the library's deadline and count, and nothing woken", async () => {
    const storage = memoryStorage(
      new Map<string, unknown>([
        [SETTINGS_FINGERPRINT_KEY, FINGERPRINT],
        [WAKES_KEY, [{ kind: "start", at: 3_000 }, ...WAKES]],
      ]),
    );
    const object = withClock(serverWith(true, storage), 900_000, 0);
    const now = vi.spyOn(Date, "now").mockReturnValue(600_000);
    try {
      await object.fetch(request());
    } finally {
      now.mockRestore();
    }
    library.fetch.mockClear();
    library.containerFetch.mockClear();

    const report = await object.awake();

    expect(report).toEqual({
      running: true,
      startedAt: 3_000,
      lastRequestAt: 600_000,
      sleepsAt: 900_000,
      inFlight: 0,
      deployedCommit: COMMIT,
      wakes: [{ kind: "start", at: 3_000 }, ...WAKES],
    });
    expect(library.fetch).not.toHaveBeenCalled();
    expect(library.containerFetch).not.toHaveBeenCalled();
  });

  it("a server with a socket open says how many are in flight and no time to sleep", async () => {
    const report = await withClock(serverWith(true), 900_000, 2).awake();

    expect(report.inFlight).toBe(2);
    expect(report.sleepsAt).toBeNull();
  });

  it("a library whose timer or count cannot be read reads as null", async () => {
    const report = await withClock(serverWith(true), Number.NaN, "two" as unknown as number).awake();

    expect(report.inFlight).toBeNull();
    expect(report.sleepsAt).toBeNull();

    // Nothing in flight, so the deadline is read: a NaN or an infinite one is no time either.
    for (const deadline of [Number.NaN, Number.POSITIVE_INFINITY]) {
      const idle = await withClock(serverWith(true), deadline, 0).awake();
      expect(idle.inFlight, String(deadline)).toBe(0);
      expect(idle.sleepsAt, String(deadline)).toBeNull();
    }
  });

  it("a context that names no container reads as asleep, and nothing is woken", async () => {
    const report = await withClock(serverWithCtx({}, SETTINGS), 900_000, 0).awake();

    expect(report.running).toBe(false);
    expect(report.startedAt).toBeNull();
    expect(report.inFlight).toBeNull();
    expect(report.sleepsAt).toBeNull();
    expect(library.startAndWaitForPorts).not.toHaveBeenCalled();
  });

  it("a running server's start is its newest start row, past a newer stop row a failing storage left on top", async () => {
    // A start whose row was never written (a storage that fails loses a row) leaves the last stop newest.
    const storage = memoryStorage(new Map<string, unknown>([[WAKES_KEY, WAKES]]));

    const report = await serverWith(true, storage).awake();

    expect(report.wakes[0]).toEqual({ kind: "stop", at: 2_000 });
    expect(report.startedAt).toBe(1_000);
  });

  it("keeps each start and stop, newest first, and only the last WAKES_KEPT", async () => {
    const storage = memoryStorage();
    const object = serverWith(false, storage);
    const now = vi.spyOn(Date, "now");
    try {
      for (let n = 0; n < WAKES_KEPT + 3; n += 1) {
        now.mockReturnValue(n);
        await (n % 2 === 0 ? object.onStart() : object.onStop());
      }
    } finally {
      now.mockRestore();
    }

    const { wakes } = await object.awake();

    expect(wakes).toHaveLength(WAKES_KEPT);
    expect(wakes[0]).toEqual({ kind: "start", at: WAKES_KEPT + 2 });
    expect(wakes[1]).toEqual({ kind: "stop", at: WAKES_KEPT + 1 });
    expect(wakes.at(-1)).toEqual({ kind: "stop", at: 3 });
  });

  it("a storage that fails loses a row and the list, never the start, the stop or the answer", async () => {
    const storage = memoryStorage();
    storage.get.mockRejectedValue(new Error("storage down"));
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const object = serverWith(false, storage);

    await expect(object.onStart()).resolves.toBeUndefined();
    await expect(object.onStop()).resolves.toBeUndefined();
    expect((await object.awake()).wakes).toEqual([]);
    expect(warn).toHaveBeenCalledWith("server.wake_unwritten", expect.any(Error));
    expect(warn).toHaveBeenCalledWith("server.wakes_unreadable", expect.any(Error));
  });

  it("drops a stored row that is no wake", () => {
    expect(wakesOf([{ kind: "start", at: 1 }, { kind: "nap", at: 2 }, { kind: "stop", at: "3" }, null, 4])).toEqual([
      { kind: "start", at: 1 },
    ]);
    expect(wakesOf(undefined)).toEqual([]);
  });
});

describe("R9324004 the Roblox profile", () => {
  it("R9324004 is answered without the server on a site on Amplify, and is not found on one that isn't", async () => {
    const get = vi.fn();
    const site = (backend: string): Env =>
      ({
        SERVER: { get, idFromName: vi.fn() },
        AMPLIFY_BACKEND_URL: backend,
        ENGINE_SECRET_KEY: "a key",
      }) as unknown as Env;
    const url = `https://jackioh.com${ROBLOX_PROFILE_PATH}`;
    const onAmplify = site("https://backend.example.test");
    expect((await worker.fetch(new Request(url), onAmplify, REQUEST_CTX)).status).toBe(401);
    expect((await worker.fetch(new Request(url), site(""), REQUEST_CTX)).status).toBe(404);
    expect(get).not.toHaveBeenCalled();
  });

  it("runs to its end though the caller hangs up, so the call still counts against its address", async () => {
    const waitUntil = vi.fn<(promise: Promise<unknown>) => void>();
    const env = { AMPLIFY_BACKEND_URL: "https://backend.example.test", ENGINE_SECRET_KEY: "a key" } as unknown as Env;
    const answer = await worker.fetch(new Request(`https://jackioh.com${ROBLOX_PROFILE_PATH}`), env, {
      waitUntil,
      passThroughOnException: vi.fn(),
    } as unknown as ExecutionContext);
    expect(waitUntil).toHaveBeenCalledOnce();
    expect(await waitUntil.mock.calls[0]?.[0]).toBe(answer);
  });
});

describe("R9600000 the visitor's country", () => {
  it("R9600000 answers the country and wakes no server", async () => {
    const get = vi.fn();
    const env = { SERVER: { get, idFromName: vi.fn() } } as unknown as Env;
    const request = new Request<unknown, IncomingRequestCfProperties>(`https://jackioh.com${COUNTRY_PATH}`);
    Object.defineProperty(request, "cf", { value: { country: "BR" } });
    const answer = await worker.fetch(request, env, REQUEST_CTX);
    expect(answer.status).toBe(200);
    expect(await answer.json()).toEqual({ country: "BR" });
    expect(get).not.toHaveBeenCalled();
  });
});
