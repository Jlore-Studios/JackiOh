// R4605000: a tab left open across a deploy notices the next build when it wakes.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  UPDATE_CHECK_MIN_MS,
  UPDATE_FETCH_TIMEOUT_MS,
  UPDATE_RELOAD_KEY,
  buildOutdated,
  checkForUpdate,
  claimUpdateReload,
  noteReloadedEntry,
  readDeployedEntry,
  resetUpdateForTests,
  runningEntry,
  updateWaiting,
} from "./update.ts";

const RUNNING = "/assets/index-old.js";
const NEWER = "/assets/index-new.js";

let script: HTMLScriptElement | null = null;

function deployed(entry: unknown, ok = true): void {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({
      ok,
      json: async () => entry,
    })),
  );
}

function fetchCalls(): number {
  return (fetch as unknown as ReturnType<typeof vi.fn>).mock.calls.length;
}

beforeEach(() => {
  resetUpdateForTests();
  window.sessionStorage.clear();
  script = document.createElement("script");
  script.type = "module";
  script.src = RUNNING;
  document.head.append(script);
});

afterEach(() => {
  script?.remove();
  script = null;
  vi.unstubAllGlobals();
  resetUpdateForTests();
  window.sessionStorage.clear();
});

describe("R4605000 the tab checks the deployed build", () => {
  it("R4605000 a newer version.json sets the update as waiting", async () => {
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(true);
    expect(updateWaiting()).toBe(true);
    expect(fetchCalls()).toBe(1);
  });

  it("R4605000 the same entry sets nothing waiting", async () => {
    deployed({ entry: RUNNING });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    expect(updateWaiting()).toBe(false);
  });

  it("R4605000 a failed fetch sets nothing waiting", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        throw new TypeError("Failed to fetch");
      }),
    );
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    expect(updateWaiting()).toBe(false);
  });

  it("R4605000 a non-ok answer sets nothing waiting", async () => {
    deployed({ entry: NEWER }, false);
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    expect(updateWaiting()).toBe(false);
  });

  it("R4605000 an answer naming no entry sets nothing waiting", async () => {
    for (const body of [{}, { entry: "" }, { entry: 42 }, null, []]) {
      vi.unstubAllGlobals();
      resetUpdateForTests();
      deployed(body);
      expect(await readDeployedEntry()).toBeNull();
      expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    }
  });

  it("R4605000 a check inside the interval sends no request", async () => {
    deployed({ entry: RUNNING });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    expect(fetchCalls()).toBe(1);
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS + UPDATE_CHECK_MIN_MS - 1, "production")).toBe(false);
    expect(fetchCalls()).toBe(1);
  });

  it("R4605000 a check past the interval sends again and sees the newer build", async () => {
    deployed({ entry: RUNNING });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    vi.unstubAllGlobals();
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS * 2, "production")).toBe(true);
    expect(updateWaiting()).toBe(true);
  });

  it("R4605000 outside a production build no request is sent and nothing waits", async () => {
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "development")).toBe(false);
    expect(updateWaiting()).toBe(false);
    expect(fetchCalls()).toBe(0);
  });

  it("R4605000 a tab whose running entry cannot be read waits on nothing", async () => {
    script?.remove();
    script = null;
    expect(runningEntry()).toBeNull();
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(false);
    expect(updateWaiting()).toBe(false);
  });

  it("R4605000 the running entry is the document's module script", () => {
    expect(runningEntry()).toBe(RUNNING);
  });

  it("R4605000 two wakes inside the window send one read", async () => {
    let answer: (entry: unknown) => void = () => {};
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise((resolve) => {
            answer = (entry) => {
              resolve({ ok: true, json: async () => entry });
            };
          }),
      ),
    );
    const first = checkForUpdate(UPDATE_CHECK_MIN_MS, "production");
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS + 1, "production")).toBe(false);
    expect(fetchCalls()).toBe(1);
    answer({ entry: NEWER });
    expect(await first).toBe(true);
    expect(fetchCalls()).toBe(1);
  });

  it("R4605000 a second newer build replaces the one waiting", async () => {
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(true);
    vi.unstubAllGlobals();
    deployed({ entry: "/assets/index-newer.js" });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS * 2, "production")).toBe(true);
    expect(fetchCalls()).toBe(1);
    expect(updateWaiting()).toBe(true);
  });

  it("R4605000 a rollback to the running entry leaves the update waiting", async () => {
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS, "production")).toBe(true);
    vi.unstubAllGlobals();
    deployed({ entry: RUNNING });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS * 2, "production")).toBe(true);
    expect(fetchCalls()).toBe(1);
    expect(updateWaiting()).toBe(true);
  });
});

describe("R4605000 a check that gets no answer gives up", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  function hanging(): void {
    vi.stubGlobal(
      "fetch",
      vi.fn(() => new Promise<never>(() => {})),
    );
  }

  it("R4605000 a fetch that never answers resolves to no update after the timeout", async () => {
    hanging();
    let settled: boolean | null = null;
    const check = checkForUpdate(UPDATE_CHECK_MIN_MS, "production").then((value) => {
      settled = value;
      return value;
    });
    await vi.advanceTimersByTimeAsync(UPDATE_FETCH_TIMEOUT_MS - 1);
    expect(settled).toBeNull();
    await vi.advanceTimersByTimeAsync(1);
    expect(await check).toBe(false);
    expect(updateWaiting()).toBe(false);
    const init = (fetch as unknown as ReturnType<typeof vi.fn>).mock.calls[0]?.[1] as RequestInit;
    expect(init.signal?.aborted).toBe(true);
  });

  it("R4605000 a stalled body gives up too", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: true, json: () => new Promise<never>(() => {}) })),
    );
    const check = checkForUpdate(UPDATE_CHECK_MIN_MS, "production");
    await vi.advanceTimersByTimeAsync(UPDATE_FETCH_TIMEOUT_MS);
    expect(await check).toBe(false);
    expect(updateWaiting()).toBe(false);
  });

  it("R4605000 a wake past the interval retries after a timeout", async () => {
    hanging();
    const first = checkForUpdate(UPDATE_CHECK_MIN_MS, "production");
    await vi.advanceTimersByTimeAsync(UPDATE_FETCH_TIMEOUT_MS);
    expect(await first).toBe(false);
    expect(fetchCalls()).toBe(1);
    // The timed-out check still used its window: a wake inside it sends nothing.
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS * 2 - 1, "production")).toBe(false);
    expect(fetchCalls()).toBe(1);
    vi.unstubAllGlobals();
    deployed({ entry: NEWER });
    expect(await checkForUpdate(UPDATE_CHECK_MIN_MS * 2, "production")).toBe(true);
    expect(updateWaiting()).toBe(true);
    expect(fetchCalls()).toBe(1);
  });

  it("R4605000 a quick answer leaves no timer pending", async () => {
    deployed({ entry: NEWER });
    expect(await readDeployedEntry()).toBe(NEWER);
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("R4605000 a reloaded entry is remembered for the tab", () => {
  it("R4605000 the first failure for an entry reloads, its repeat does not", () => {
    expect(noteReloadedEntry(NEWER)).toBe(false);
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBe(NEWER);
    expect(noteReloadedEntry(NEWER)).toBe(true);
    expect(noteReloadedEntry("/assets/index-newer.js")).toBe(false);
  });

  it("R4605000 a storage failure shows the panel instead of reloading", () => {
    // True is the panel path in main.tsx's boundary: false would reload with no recourse.
    // The spies sit on `Storage.prototype`: this jsdom never calls an own-property `getItem`.
    const getItem = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new DOMException("denied");
    });
    try {
      expect(noteReloadedEntry(NEWER)).toBe(true);
    } finally {
      getItem.mockRestore();
    }
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("denied");
    });
    try {
      expect(noteReloadedEntry(NEWER)).toBe(true);
    } finally {
      setItem.mockRestore();
    }
  });

  it("R4605000 missing session storage shows the panel instead of reloading", () => {
    // True is the panel path in main.tsx's boundary: false would reload with no recourse.
    // A blocked frame's `window.sessionStorage` getter itself throws, before any read or write.
    const saved = Object.getOwnPropertyDescriptor(window, "sessionStorage");
    Object.defineProperty(window, "sessionStorage", {
      configurable: true,
      get: (): never => {
        throw new DOMException("denied");
      },
    });
    try {
      expect(noteReloadedEntry(NEWER)).toBe(true);
    } finally {
      if (saved !== undefined) Object.defineProperty(window, "sessionStorage", saved);
      else delete (window as unknown as Record<string, unknown>).sessionStorage;
    }
  });
});

describe("R4605000 the reload after a chunk failed to load", () => {
  it("R4605000 the shared reload runs once for a new build and not for the same one", async () => {
    deployed({ entry: RUNNING });
    expect(await claimUpdateReload()).toBe(false);
    deployed({ entry: NEWER });
    expect(await claimUpdateReload()).toBe(true);
    expect(await claimUpdateReload()).toBe(false);
  });
});

describe("R9308000 a reload into a newer build is claimed", () => {
  it("R9308000 a reload is claimed once per newer entry, and never for the same build or an unreadable one", async () => {
    deployed({ entry: RUNNING });
    expect(await claimUpdateReload()).toBe(false);
    deployed({ entry: NEWER }, false);
    expect(await claimUpdateReload()).toBe(false);
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();
    deployed({ entry: NEWER });
    expect(await claimUpdateReload()).toBe(true);
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBe(NEWER);
    expect(await claimUpdateReload()).toBe(false);
  });

  it("R9308000 a claim no longer wanted once the read answers leaves the entry unnoted", async () => {
    deployed({ entry: NEWER });
    expect(await claimUpdateReload(() => false)).toBe(false);
    expect(fetchCalls()).toBe(1);
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();
    expect(await claimUpdateReload()).toBe(true);
  });
});

describe("R9582000 a panel asks whether the build is outdated", () => {
  it("R9582000 an outdated build is told without using up the reload", async () => {
    deployed({ entry: NEWER });
    expect(await buildOutdated()).toBe(true);
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();
    expect(updateWaiting()).toBe(false);
    // A screen that fails afterwards still has its one reload.
    expect(await claimUpdateReload()).toBe(true);

    deployed({ entry: RUNNING });
    expect(await buildOutdated()).toBe(false);

    deployed({ entry: NEWER }, false);
    expect(await buildOutdated()).toBe(false);
  });
});
