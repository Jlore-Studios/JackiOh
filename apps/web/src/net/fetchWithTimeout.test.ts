// The fetch that cannot hang (net/fetchWithTimeout.ts): a stall rejects and aborts, a fast fetch
// passes through untouched, and an aborted caller sends nothing.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { FetchTimeoutError, fetchWithTimeout } from "./fetchWithTimeout.ts";

const TIMEOUT_MS = 1_000;

function hung(): { fetch: ReturnType<typeof vi.fn>; signals: AbortSignal[] } {
  const signals: AbortSignal[] = [];
  const fetch = vi.fn((input: string | URL, init?: RequestInit) => {
    if (init?.signal != null) signals.push(init.signal);
    return new Promise<Response>(() => {});
  });
  vi.stubGlobal("fetch", fetch);
  return { fetch, signals };
}

/** A browser's `fetch`: its promise rejects with the signal's reason from inside `abort()`. */
function abortRejecting(): AbortSignal[] {
  const signals: AbortSignal[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((_input: string | URL, init?: RequestInit) => {
      const signal = init?.signal;
      if (signal == null) throw new Error("no signal");
      signals.push(signal);
      return new Promise<Response>((_resolve, reject) => {
        signal.addEventListener("abort", () => {
          reject(signal.reason);
        });
      });
    }),
  );
  return signals;
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

async function rejects(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (cause) {
    return cause;
  }
  throw new Error("resolved");
}

describe("fetchWithTimeout", () => {
  it("a fetch that never answers rejects at the timeout and aborts its signal", async () => {
    const { fetch, signals } = hung();

    const pending = fetchWithTimeout("https://example.test/engine.br", {}, TIMEOUT_MS);
    const cause = rejects(pending);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = (await cause) as FetchTimeoutError;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.timeoutMs).toBe(TIMEOUT_MS);
    expect(error.url).toBe("https://example.test/engine.br");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(signals).toHaveLength(1);
    expect(signals[0]?.aborted).toBe(true);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("#7925 a stall rejects with FetchTimeoutError even when fetch rejects on abort", async () => {
    const signals = abortRejecting();

    const cause = rejects(fetchWithTimeout("https://example.test/engine.br", {}, TIMEOUT_MS));
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = await cause;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect((error as FetchTimeoutError).url).toBe("https://example.test/engine.br");
    expect(signals[0]?.aborted).toBe(true);
  });

  it("#7925 a caller abort rejects with the caller's reason even when fetch rejects on abort", async () => {
    abortRejecting();
    const controller = new AbortController();
    const reason = new Error("the page went away");

    const cause = rejects(fetchWithTimeout("https://example.test/engine.br", { signal: controller.signal }, TIMEOUT_MS));
    controller.abort(reason);

    expect(await cause).toBe(reason);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("a fast fetch resolves unchanged, with its init passed through and no timer left", async () => {
    const response = new Response(new Uint8Array([0, 97, 115, 109]), {
      headers: { "Content-Type": "application/wasm" },
    });
    const seen: (RequestInit | undefined)[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_input: string | URL, init?: RequestInit) => {
        seen.push(init);
        return response;
      }),
    );

    const answered = await fetchWithTimeout(new URL("https://example.test/engine.br"), { priority: "low" }, TIMEOUT_MS);

    expect(answered).toBe(response);
    expect(seen[0]?.priority).toBe("low");
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("an already-aborted caller signal rejects without fetching", async () => {
    const { fetch } = hung();
    const controller = new AbortController();
    controller.abort(new DOMException("gone", "AbortError"));

    await expect(fetchWithTimeout("https://example.test/engine.br", { signal: controller.signal }, TIMEOUT_MS)).rejects.toThrow(
      "gone",
    );
    expect(fetch).not.toHaveBeenCalled();
  });

  it("a caller abort mid-flight rejects and leaves no timer", async () => {
    const { fetch } = hung();
    const controller = new AbortController();

    const pending = fetchWithTimeout("https://example.test/engine.br", { signal: controller.signal }, TIMEOUT_MS);
    const cause = rejects(pending);
    controller.abort(new Error("the page went away"));
    await expect(pending).rejects.toThrow("the page went away");
    await cause;
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });
});
