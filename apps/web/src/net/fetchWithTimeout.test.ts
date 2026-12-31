// The fetch that cannot hang (net/fetchWithTimeout.ts): a stall rejects and aborts, a fast fetch
// passes through untouched, an aborted caller sends nothing, and a body read shares the one
// deadline unless its reader says it is still hearing from the server (R9520000).

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { FetchTimeoutError, fetchWithTimeout, readArriving } from "./fetchWithTimeout.ts";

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

  it("a stalled POST names POST and the URL", async () => {
    hung();
    const url = "https://example.test/decks";

    const cause = rejects(fetchWithTimeout(url, { method: "POST" }, TIMEOUT_MS));
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = (await cause) as FetchTimeoutError;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.message).toContain(`POST ${url}`);
    expect(error.method).toBe("POST");
    expect(error.timeoutMs).toBe(TIMEOUT_MS);
    expect(error.url).toBe(url);
  });

  it("a stalled default names GET", async () => {
    hung();
    const url = "https://example.test/decks";

    const cause = rejects(fetchWithTimeout(url, {}, TIMEOUT_MS));
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS);
    const error = (await cause) as FetchTimeoutError;

    expect(error).toBeInstanceOf(FetchTimeoutError);
    expect(error.message).toContain(`GET ${url}`);
    expect(error.method).toBe("GET");
    expect(error.timeoutMs).toBe(TIMEOUT_MS);
    expect(error.url).toBe(url);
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

  /** A response whose body the test feeds chunk by chunk. */
  function fed(): { response: Response; push: (...bytes: number[]) => void; end: () => void } {
    let source!: ReadableStreamDefaultController<Uint8Array>;
    const response = new Response(
      new ReadableStream<Uint8Array>({
        start(controller) {
          source = controller;
        },
      }),
    );
    return {
      response,
      push: (...bytes) => {
        source.enqueue(new Uint8Array(bytes));
      },
      end: () => {
        source.close();
      },
    };
  }

  function answering(answer: Promise<Response>): AbortSignal[] {
    const signals: AbortSignal[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((_input: string | URL, init?: RequestInit) => {
        if (init?.signal != null) signals.push(init.signal);
        return answer;
      }),
    );
    return signals;
  }

  it("R9520000 a body that keeps arriving outlasts the wait and resolves whole, with no timer left", async () => {
    const body = fed();
    const signals = answering(Promise.resolve(body.response));

    const pending = fetchWithTimeout("https://example.test/track", {}, TIMEOUT_MS, readArriving);
    const sent: number[] = [];
    for (let i = 0; i < 100; i += 1) {
      await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
      body.push(i, i);
      sent.push(i, i);
    }
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    body.end();
    const fetched = await pending;

    expect(fetched.response).toBe(body.response);
    expect(fetched.body.byteLength).toBe(sent.length);
    expect([...new Uint8Array(fetched.body)]).toEqual(sent);
    expect(signals[0]?.aborted).toBe(false);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("R9520000 a body that stops for the wait rejects with FetchTimeoutError and aborts its signal", async () => {
    const body = fed();
    const signals = answering(Promise.resolve(body.response));

    const cause = rejects(fetchWithTimeout("https://example.test/track", {}, TIMEOUT_MS, readArriving));
    for (let i = 0; i < 3; i += 1) {
      await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
      body.push(i);
    }
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    expect(signals[0]?.aborted, "1 ms left of the silence allowed").toBe(false);
    await vi.advanceTimersByTimeAsync(1);

    expect(await cause).toBeInstanceOf(FetchTimeoutError);
    expect(signals[0]?.aborted).toBe(true);
    body.push(9);
    await vi.advanceTimersByTimeAsync(0);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("R9520000 late headers leave the body a fresh wait", async () => {
    const body = fed();
    let resolveHeaders!: (response: Response) => void;
    answering(
      new Promise<Response>((resolve) => {
        resolveHeaders = resolve;
      }),
    );

    const pending = fetchWithTimeout("https://example.test/track", {}, TIMEOUT_MS, readArriving);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    resolveHeaders(body.response);
    await vi.advanceTimersByTimeAsync(TIMEOUT_MS - 1);
    body.push(7);
    body.end();

    expect((await pending).body.byteLength).toBe(1);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("R9520000 a caller abort during an idle-waited body rejects with the caller's reason and leaves no timer", async () => {
    const body = fed();
    const signals = answering(Promise.resolve(body.response));
    const controller = new AbortController();
    const reason = new Error("the page went away");

    const cause = rejects(fetchWithTimeout("https://example.test/track", { signal: controller.signal }, TIMEOUT_MS, readArriving));
    await vi.advanceTimersByTimeAsync(10);
    body.push(1);
    await vi.advanceTimersByTimeAsync(10);
    controller.abort(reason);

    expect(await cause).toBe(reason);
    expect(signals[0]?.aborted).toBe(true);
    expect(vi.getTimerCount(), "the timer is cleared").toBe(0);
  });

  it("R9520000 a caller abort after the headers still aborts the body of a response handed back unread", async () => {
    const signals = answering(Promise.resolve(fed().response));
    const controller = new AbortController();

    await fetchWithTimeout("https://example.test/engine.br", { signal: controller.signal }, TIMEOUT_MS);
    expect(signals[0]?.aborted).toBe(false);
    controller.abort();

    expect(signals[0]?.aborted).toBe(true);
  });
});
