// The fetch that cannot hang (net/fetchWithTimeout.ts): a stall rejects and aborts, a fast fetch
// passes through untouched, an aborted caller sends nothing, and a body read shares the one
// deadline instead of starting a fresh wait.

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

  it("a stalled body after fast headers rejects at the same overall deadline", async () => {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        if (init?.signal != null) signals.push(init.signal);
        const response = new Response("packs", { status: 200 });
        vi.spyOn(response, "text").mockReturnValue(new Promise<string>(() => {}));
        return Promise.resolve(response);
      }),
    );

    const cause = rejects(
      fetchWithTimeout("https://example.test/packs", {}, TIMEOUT_MS, (answer) => answer.text()),
    );
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = (await cause) as FetchTimeoutError;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.timeoutMs).toBe(TIMEOUT_MS);
    expect(error.url).toBe("https://example.test/packs");
    expect(signals).toHaveLength(1);
    expect(signals[0]?.aborted).toBe(true);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("late headers leave only the rest of the wait for the body, not a fresh one", async () => {
    let resolveHeaders!: (response: Response) => void;
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise<Response>((resolve) => {
            resolveHeaders = resolve;
          }),
      ),
    );

    const cause = rejects(
      fetchWithTimeout("https://example.test/packs", {}, TIMEOUT_MS, (answer) => answer.text()),
    );
    let settled = false;
    void cause.then(
      () => {
        settled = true;
      },
      () => {
        settled = true;
      },
    );
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 400);
    const response = new Response("packs", { status: 200 });
    vi.spyOn(response, "text").mockReturnValue(new Promise<string>(() => {}));
    resolveHeaders(response);
    await vi.advanceTimersByTimeAsync(399);
    expect(settled, "399 ms left of the wait: still out").toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(await cause).toBeInstanceOf(FetchTimeoutError);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("#7925 a stalled body rejects with FetchTimeoutError even when the body rejects on abort", async () => {
    let signal: AbortSignal | undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        signal = init?.signal ?? undefined;
        const response = new Response("packs", { status: 200 });
        // A body tied to the signal, as a browser's is: aborting rejects the read at once.
        vi.spyOn(response, "text").mockImplementation(
          () =>
            new Promise<string>((_resolve, reject) => {
              signal?.addEventListener("abort", () => {
                reject(signal?.reason);
              });
            }),
        );
        return Promise.resolve(response);
      }),
    );

    const cause = rejects(
      fetchWithTimeout("https://example.test/packs", {}, TIMEOUT_MS, (answer) => answer.text()),
    );
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = (await cause) as FetchTimeoutError;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect((error as FetchTimeoutError).url).toBe("https://example.test/packs");
    expect(signal?.aborted).toBe(true);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("a fast body resolves with the response and its body, and no timer is left", async () => {
    const response = new Response(JSON.stringify({ packs: [] }), { status: 200 });
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => response),
    );

    const fetched = await fetchWithTimeout("https://example.test/packs", {}, TIMEOUT_MS, (answer) => answer.text());

    expect(fetched.response).toBe(response);
    expect(fetched.body).toBe(JSON.stringify({ packs: [] }));
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("a caller abort during the body rejects with the caller's reason and leaves no timer", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        const response = new Response("packs", { status: 200 });
        vi.spyOn(response, "text").mockReturnValue(new Promise<string>(() => {}));
        return response;
      }),
    );
    const controller = new AbortController();
    const reason = new Error("the page went away");

    const pending = fetchWithTimeout(
      "https://example.test/packs",
      { signal: controller.signal },
      TIMEOUT_MS,
      (answer) => answer.text(),
    );
    const cause = rejects(pending);
    await vi.advanceTimersByTimeAsync(10);
    controller.abort(reason);

    expect(await cause).toBe(reason);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });
});
