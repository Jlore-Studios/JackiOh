// R9564000: a language's file is asked for again after a failed load, at its own address. That a real browser answers a
// second `import()` from memory, and that the fetch gets past it, is e2e/cypress/e2e/67-language-retry.cy.ts's.

import { afterEach, describe, expect, it, vi } from "vitest";

import { REFETCH_SILENCE_MS, importOrFetch, importsOrFetches, isDictionary, isLanguageFile } from "./importOrFetch.ts";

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

  it("R9564000 a failed import rejects, and later asks fetch the file until one succeeds", async () => {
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

  /** A loader whose `import()` has already failed, so that every ask from here on is for the fetched file. */
  const afterFailedImport = async (imported = vi.fn(() => Promise.reject(new Error("offline")))): Promise<() => Promise<unknown>> => {
    const load = importOrFetch<unknown>(imported, () => ADDRESS);
    await expect(load()).rejects.toThrow("offline");
    return load;
  };

  it("R9564000 a file fetched once is kept: later asks send no request", async () => {
    const fetched = vi.fn(() => answer(CHINESE));
    vi.stubGlobal("fetch", fetched);
    const imported = vi.fn(() => Promise.reject(new Error("offline")));
    const load = await afterFailedImport(imported);
    const first = await load();
    expect(first).toEqual(CHINESE);
    await expect(load()).resolves.toBe(first);
    await expect(load()).resolves.toBe(first);
    expect(fetched).toHaveBeenCalledTimes(1);
    expect(imported).toHaveBeenCalledTimes(1);
  });

  it("R9564000 a failed fetch is not kept, whatever failed", async () => {
    const fetched = vi.fn(() => answer(CHINESE));
    fetched
      .mockImplementationOnce(() => Promise.reject(new TypeError("network down")))
      .mockImplementationOnce(() => answer({}, 503))
      .mockImplementationOnce(() => Promise.resolve(new Response("<!doctype html>")));
    vi.stubGlobal("fetch", fetched);
    const load = await afterFailedImport();
    await expect(load()).rejects.toThrow("network down");
    await expect(load()).rejects.toThrow("503");
    await expect(load()).rejects.toThrow(SyntaxError);
    const good = await load();
    expect(good).toEqual(CHINESE);
    await expect(load()).resolves.toBe(good);
    expect(fetched).toHaveBeenCalledTimes(4);
  });

  it("R9564000 asks made during one fetch share it", async () => {
    let respond: (response: Response) => void = () => {};
    const fetched = vi.fn(
      () =>
        new Promise<Response>((resolve) => {
          respond = resolve;
        }),
    );
    vi.stubGlobal("fetch", fetched);
    const load = await afterFailedImport();
    const both = Promise.all([load(), load()]);
    await vi.waitFor(() => expect(fetched).toHaveBeenCalled());
    respond(new Response(JSON.stringify(CHINESE)));
    const [first, second] = await both;
    expect(first).toEqual(CHINESE);
    expect(second).toBe(first);
    expect(fetched).toHaveBeenCalledTimes(1);
  });

  it("R9564000 asks that share a failed fetch all reject, and the next ask sends another", async () => {
    const fetched = vi.fn(() => answer(CHINESE));
    fetched.mockImplementationOnce(() => answer({}, 503));
    vi.stubGlobal("fetch", fetched);
    const load = await afterFailedImport();
    const first = load();
    const second = load();
    await Promise.all([expect(first).rejects.toThrow("503"), expect(second).rejects.toThrow("503")]);
    expect(fetched).toHaveBeenCalledTimes(1);
    await expect(load()).resolves.toEqual(CHINESE);
    expect(fetched).toHaveBeenCalledTimes(2);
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

  it.each([
    ["an array", []],
    ["null", null],
    ["an error envelope of strings", { error: "not found" }],
    ["an error envelope of objects", { error: { code: "x" } }],
    ["a number for a sentence", { Back: 1 }],
    ["a plural without other", { Back: { one: "x" } }],
    ["a plural with a number", { Back: { one: 1, other: "x" } }],
  ])("R9564000 a 200 answer that is no dictionary is not kept, and the next ask fetches again: %s", async (_, wrong) => {
    const fetched = vi.fn(() => answer(CHINESE));
    fetched.mockImplementationOnce(() => answer(wrong));
    vi.stubGlobal("fetch", fetched);
    const load = importOrFetch<unknown>(() => Promise.reject(new Error("offline")), () => ADDRESS, isDictionary);
    await expect(load()).rejects.toThrow("offline");
    await expect(load()).rejects.toThrow(`no language file from ${ADDRESS}`);
    const good = await load();
    expect(good).toEqual(CHINESE);
    await expect(load()).resolves.toBe(good);
    expect(fetched).toHaveBeenCalledTimes(2);
  });

  it("R9564000 asks that share a wrong-shaped answer all reject, and the next ask sends another", async () => {
    const fetched = vi.fn(() => answer(CHINESE));
    fetched.mockImplementationOnce(() => answer([]));
    vi.stubGlobal("fetch", fetched);
    const load = await afterFailedImport();
    const first = load();
    const second = load();
    await Promise.all([expect(first).rejects.toThrow("no language file"), expect(second).rejects.toThrow("no language file")]);
    expect(fetched).toHaveBeenCalledTimes(1);
    await expect(load()).resolves.toEqual(CHINESE);
    expect(fetched).toHaveBeenCalledTimes(2);
  });

  it("R9564000 an import that gives the wrong shape counts as failed, and the next ask fetches the address", async () => {
    const fetched = vi.fn(() => answer(CHINESE));
    vi.stubGlobal("fetch", fetched);
    const imported = vi.fn(() => Promise.resolve<unknown>({ Back: 1 }));
    const load = importOrFetch(imported, () => ADDRESS, isDictionary);
    await expect(load()).rejects.toThrow("no language file from its import");
    expect(fetched).not.toHaveBeenCalled();
    await expect(load()).resolves.toEqual(CHINESE);
    expect(imported).toHaveBeenCalledTimes(1);
    expect(fetched).toHaveBeenCalledTimes(1);
  });

  it("R9564000 a file of a glob is held to the same check", async () => {
    const given = (value: unknown) => ({ "./ko.json": () => Promise.resolve(value) });
    const addresses = { "./ko.json": "/assets/ko-1.json" };
    for (const wrong of [[], { error: "not found" }]) {
      await expect(importsOrFetches(given(wrong), addresses)["ko"]?.()).rejects.toThrow("no language file");
    }
    const nested = { Back: 1 };
    await expect(importsOrFetches(given(nested), addresses)["ko"]?.()).resolves.toBe(nested);
    await expect(importsOrFetches(given(nested), addresses, isDictionary)["ko"]?.()).rejects.toThrow("no language file");
  });

  it("R9564000 every shipped language file passes its check", () => {
    const groups = [
      [import.meta.glob<unknown>("./*.json", { import: "default", eager: true }), isDictionary],
      [import.meta.glob<unknown>("../../../../crates/cards/chinese*.json", { import: "default", eager: true }), isLanguageFile],
      [import.meta.glob<unknown>("../../../../crates/cards/languages/*.json", { import: "default", eager: true }), isLanguageFile],
      [import.meta.glob<unknown>("../battlegrounds/bartender/lines/*.json", { import: "default", eager: true }), isLanguageFile],
      [import.meta.glob<unknown>("../battlegrounds/bartender/recordings.json", { import: "default", eager: true }), isLanguageFile],
    ] as const;
    for (const [files, fits] of groups) {
      expect(Object.keys(files)).not.toEqual([]);
      expect(Object.entries(files).filter(([, value]) => !fits(value)).map(([path]) => path)).toEqual([]);
    }
  });
});
