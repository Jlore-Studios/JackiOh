// R9564000: a language's file is asked for again after a failed load, at its own address. That a real browser answers a
// second `import()` from memory, and that the fetch gets past it, is e2e/cypress/e2e/67-language-retry.cy.ts's.

import { afterEach, describe, expect, it, vi } from "vitest";

import { REFETCH_SILENCE_MS, importOrFetch, importsOrFetches } from "./importOrFetch.ts";

const ADDRESS = "/assets/zh-CN-abc.json";
const CHINESE = { Back: "返回" };

const answer = (body: unknown, status = 200): Promise<Response> => Promise.resolve(new Response(JSON.stringify(body), { status }));

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("R9564000 a file whose import failed is fetched from its address", () => {
  it("R9564000 imports while that works, and sends no request", async () => {
    const fetched = vi.fn();
    vi.stubGlobal("fetch", fetched);
    const imported = vi.fn(() => Promise.resolve(CHINESE));
    const load = importOrFetch(imported, () => ADDRESS);
    await expect(load()).resolves.toBe(CHINESE);
    await expect(load()).resolves.toBe(CHINESE);
    expect(imported).toHaveBeenCalledTimes(2);
    expect(fetched).not.toHaveBeenCalled();
  });

  it("R9564000 a failed import rejects, and every later ask fetches the file instead", async () => {
    const fetched = vi.fn<(address: string) => Promise<Response>>(() => answer(CHINESE));
    vi.stubGlobal("fetch", fetched);
    const imported = vi.fn(() => Promise.reject(new Error("offline")));
    const load = importOrFetch(imported, () => ADDRESS);
    await expect(load()).rejects.toThrow("offline");
    expect(fetched).not.toHaveBeenCalled();
    fetched.mockImplementationOnce(() => answer({}, 503));
    await expect(load()).rejects.toThrow("503");
    await expect(load()).resolves.toEqual(CHINESE);
    expect(imported).toHaveBeenCalledTimes(1);
    expect(fetched.mock.calls.map(([address]) => address)).toEqual([ADDRESS, ADDRESS]);
  });

  it("R9564000 a fetch that hears nothing is given up, and the next ask sends another", async () => {
    vi.useFakeTimers();
    const fetched = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal("fetch", fetched);
    const load = importOrFetch(
      () => Promise.reject(new Error("offline")),
      () => ADDRESS,
    );
    await expect(load()).rejects.toThrow("offline");
    const stalled = expect(load()).rejects.toThrow("timed out");
    await vi.advanceTimersByTimeAsync(REFETCH_SILENCE_MS);
    await stalled;
    fetched.mockImplementationOnce(() => answer(CHINESE));
    await expect(load()).resolves.toEqual(CHINESE);
    expect(fetched).toHaveBeenCalledTimes(2);
  });

  it("R9564000 each file of a glob is fetched from its own address, by its stem", async () => {
    const fetched = vi.fn<(address: string) => Promise<Response>>(() => answer(CHINESE));
    vi.stubGlobal("fetch", fetched);
    const failing = (): Promise<unknown> => Promise.reject(new Error("offline"));
    const files = importsOrFetches(
      { "./languages/ko.json": failing, "./languages/es.json": failing },
      { "./languages/ko.json": "/assets/ko-1.json", "./languages/es.json": "/assets/es-2.json" },
    );
    expect(Object.keys(files)).toEqual(["ko", "es"]);
    await expect(files["es"]?.()).rejects.toThrow("offline");
    await expect(files["es"]?.()).resolves.toEqual(CHINESE);
    expect(fetched.mock.calls.map(([address]) => address)).toEqual(["/assets/es-2.json"]);
  });
});
