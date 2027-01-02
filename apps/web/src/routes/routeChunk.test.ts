// #10799, R2116000: one helper owns the intent warms' routine — once per page,
// skipped while the browser asks to save data, optionally skipped signed out,
// with a failure left to the panel's own retry.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { isChunkLoadFailure } from "../net/clientErrors.ts";
import { signIn } from "../test/stubServer.ts";
import { ENGINE_LOAD_TIMEOUT_MS } from "../wasm/index.ts";
import { ROUTE_CHUNK_LOAD_TIMEOUT_MS, makeChunkPrefetch, routeChunk } from "./routeChunk.tsx";

const stubModule = { default: (): null => null };

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
});

afterEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  Reflect.deleteProperty(navigator, "connection");
  vi.restoreAllMocks();
});

function warmChunk(options: { requireSession: boolean }): {
  load: ReturnType<typeof vi.spyOn>;
  prefetch: () => void;
  resetForTests: () => void;
} {
  const chunk = routeChunk(() => Promise.resolve(stubModule));
  const load = vi.spyOn(chunk, "load").mockResolvedValue(stubModule);
  const { prefetch, resetForTests } = makeChunkPrefetch(chunk, options);
  return { load, prefetch, resetForTests };
}

describe("#10799 the intent warm helper", () => {
  it("R2116000 a warm fires its chunk once across repeated calls", () => {
    signIn("helper-once");
    const { load, prefetch } = warmChunk({ requireSession: true });
    prefetch();
    prefetch();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("R2116000 a saver-on warm fires nothing and does not poison a later warm", () => {
    signIn("helper-saver");
    const { load, prefetch } = warmChunk({ requireSession: true });
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    prefetch();
    expect(load).not.toHaveBeenCalled();
    Reflect.deleteProperty(navigator, "connection");
    prefetch();
    prefetch();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("R2116000 a session-required warm skips signed out while a session-free warm fires", () => {
    const gated = warmChunk({ requireSession: true });
    gated.prefetch();
    expect(gated.load).not.toHaveBeenCalled();

    const open = warmChunk({ requireSession: false });
    open.prefetch();
    open.prefetch();
    expect(open.load).toHaveBeenCalledTimes(1);
  });

  it("R2116000 a session-required warm fires once signed in", () => {
    signIn("helper-session");
    const { load, prefetch } = warmChunk({ requireSession: true });
    prefetch();
    prefetch();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("R2116000 a failed warm throws nothing and the panel's own retry still runs", async () => {
    signIn("helper-retry");
    const chunk = routeChunk(() => Promise.resolve(stubModule));
    const load = vi
      .spyOn(chunk, "load")
      .mockRejectedValueOnce(new Error("flaky network"))
      .mockResolvedValue(stubModule);
    const { prefetch } = makeChunkPrefetch(chunk, { requireSession: true });
    expect(() => prefetch()).not.toThrow();
    await Promise.resolve();
    expect(load).toHaveBeenCalledTimes(1);
    prefetch();
    expect(load).toHaveBeenCalledTimes(1);
    await expect(chunk.load()).resolves.toBe(stubModule);
    expect(load).toHaveBeenCalledTimes(2);
  });
});

describe("#10972 a stalled chunk import", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("#10972 the total limit is no shorter than the engine's, so a slow, steady download gets in", () => {
    expect(ROUTE_CHUNK_LOAD_TIMEOUT_MS).toBeGreaterThanOrEqual(ENGINE_LOAD_TIMEOUT_MS);
  });

  it("#10972 a stalled chunk import rejects after ROUTE_CHUNK_LOAD_TIMEOUT_MS as a chunk-load failure", async () => {
    const chunk = routeChunk(() => new Promise<typeof stubModule>(() => {}));
    const loading = chunk.load();
    const waited = expect(loading).rejects.toThrow(/loading chunk .* failed/i);
    const failed = vi.fn();
    loading.catch(failed);
    await vi.advanceTimersByTimeAsync(ROUTE_CHUNK_LOAD_TIMEOUT_MS - 1);
    expect(failed).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    await waited;
    expect(isChunkLoadFailure(await loading.catch((error: unknown) => error))).toBe(true);
  });

  it("#10972 a loader that answers just before the deadline resolves with its module on exactly one import", async () => {
    let answer: (module: typeof stubModule) => void = () => undefined;
    const importScreen = vi.fn(
      () =>
        new Promise<typeof stubModule>((resolve) => {
          answer = resolve;
        }),
    );
    const chunk = routeChunk(importScreen);
    const first = chunk.load();
    const second = chunk.load();
    expect(importScreen).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(ROUTE_CHUNK_LOAD_TIMEOUT_MS - 1);
    answer(stubModule);
    await expect(first).resolves.toBe(stubModule);
    await expect(second).resolves.toBe(stubModule);
    expect(importScreen).toHaveBeenCalledTimes(1);
    // The timer cleared on settle: waiting past the deadline starts nothing new.
    await vi.advanceTimersByTimeAsync(ROUTE_CHUNK_LOAD_TIMEOUT_MS);
    await expect(chunk.load()).resolves.toBe(stubModule);
    expect(importScreen).toHaveBeenCalledTimes(1);
  });

  it("#10972 a timed-out attempt followed by Try again issues a fresh import", async () => {
    const importScreen = vi.fn<() => Promise<typeof stubModule>>(() => new Promise<typeof stubModule>(() => {}));
    const chunk = routeChunk(importScreen);
    const waited = expect(chunk.load()).rejects.toThrow(/loading chunk .* failed/i);
    expect(importScreen).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(ROUTE_CHUNK_LOAD_TIMEOUT_MS);
    await waited;
    importScreen.mockResolvedValueOnce(stubModule);
    await expect(chunk.load()).resolves.toBe(stubModule);
    expect(importScreen).toHaveBeenCalledTimes(2);
  });
});
