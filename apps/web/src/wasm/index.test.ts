// The wrapper over the WebAssembly module (SURFACE §10.3). Most tests import it afresh over a stand-in for
// `./pkg` (`vi.doMock`), so each starts unloaded and sees what it is sent; the last describe asks the loaded
// module itself.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { RunContent } from "@jackioh/run";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DECK_SIZE } from "../wire/engineConfig.ts";
import type { GameState } from "../wire/generated/GameState.ts";
import {
  BOOT_MODULE_FETCH_PRIORITY,
  ENGINE_DOWNLOAD_TIMEOUT_MS,
  ENGINE_LOAD_TIMEOUT_MS,
  buildAiDeck,
  catalogVersion,
  createGame,
  runContent,
  runContentAt,
  seatPlayedBy,
  type DuosState,
} from "./index.ts";

type Wasm = typeof import("./index.ts");

const PKG = "./pkg/jackioh_wasm.js";

/** An argument no binding is reached with: the call throws first. */
const ANY = undefined as never;

/** #6128: what the stubbed `compileStreaming` hands the module's `init`: the response it compiled. */
type Compiled = { readonly compiledFrom: Response };

/** `./index.ts` imported afresh, unloaded and with empty caches, over a module of `bindings`. */
async function fresh(bindings: Record<string, unknown> = {}): Promise<Wasm> {
  vi.resetModules();
  // #6128: `loadWasm` compiles the download itself and hands `init` the module; here the "module" is the response.
  vi.spyOn(WebAssembly, "compileStreaming").mockImplementation(
    async (source) => ({ compiledFrom: await source }) as Compiled as unknown as WebAssembly.Module,
  );
  vi.doMock(PKG, () => ({ default: vi.fn(), initSync: vi.fn(), init: vi.fn(), ...bindings }));
  return await import("./index.ts");
}

/** As `fresh`, and loaded from bytes as `test/setup.ts` loads the real module. */
async function loaded(bindings: Record<string, unknown> = {}): Promise<Wasm> {
  const wasm = await fresh(bindings);
  wasm.loadWasmSync(new Uint8Array(0));
  return wasm;
}

function stubFetch(respond: () => Response) {
  const fetch = vi.fn((_input: URL, _init?: RequestInit) => Promise.resolve(respond()));
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

/** The module's own `init` as `loadWasm` calls it: it gives the response its module was compiled from to `take`. */
function initFrom(take: (response: Response) => void = () => undefined) {
  return vi.fn((options: { module_or_path: Compiled }): Promise<void> => {
    take(options.module_or_path.compiledFrom);
    return Promise.resolve();
  });
}

function thrown(run: () => unknown): Error {
  try {
    run();
  } catch (cause) {
    if (cause instanceof Error) return cause;
    throw new Error(`threw a non-Error: ${String(cause)}`, { cause });
  }
  throw new Error("threw nothing");
}

async function failure(pending: Promise<unknown>): Promise<Error> {
  try {
    await pending;
  } catch (cause) {
    if (cause instanceof Error) return cause;
    throw new Error(`rejected with a non-Error: ${String(cause)}`, { cause });
  }
  throw new Error("resolved");
}

afterEach(() => {
  vi.doUnmock(PKG);
  vi.resetModules();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** Every wrapper, by the name its errors give it. */
const WRAPPERS: readonly (readonly [string, (wasm: Wasm) => unknown])[] = [
  ["createGame", (w) => w.createGame(ANY)],
  ["beginGame", (w) => w.beginGame(ANY)],
  ["reduce", (w) => w.reduce(ANY, ANY)],
  ["legalActions", (w) => w.legalActions(ANY, ANY)],
  ["viewFor", (w) => w.viewFor(ANY, ANY)],
  ["seatToAct", (w) => w.seatToAct(ANY)],
  ["hashState", (w) => w.hashState(ANY)],
  ["fold", (w) => w.fold(ANY)],
  ["replayOpen", (w) => w.replayOpen(ANY, ANY)],
  ["replayPage", (w) => w.replayPage(ANY, ANY, ANY, ANY)],
  ["lastBoardFor", (w) => w.lastBoardFor(ANY, ANY)],
  ["seatPlayedBy", (w) => w.seatPlayedBy(ANY, ANY)],
  ["combatForecast", (w) => w.combatForecast(ANY, ANY)],
  ["dealEmoteHand", (w) => w.dealEmoteHand(ANY, ANY)],
  ["previewSets", (w) => w.previewSets(ANY)],
  ["registeredCatalog", (w) => w.registeredCatalog()],
  ["catalogVersion", (w) => w.catalogVersion()],
  ["carriedVersions", (w) => w.carriedVersions()],
  ["catalogAt", (w) => w.catalogAt(ANY)],
  ["puzzleJudge", (w) => w.puzzleJudge(ANY, ANY)],
  ["runContent", (w) => w.runContent()],
  ["runContentAt", (w) => w.runContentAt(ANY)],
  ["runCheckSetup", (w) => w.runCheckSetup(ANY, ANY, ANY)],
  ["runSlotFill", (w) => w.runSlotFill(ANY, ANY, ANY)],
  ["runCreate", (w) => w.runCreate(ANY, ANY, ANY)],
  ["runReduce", (w) => w.runReduce(ANY, ANY, ANY)],
  ["runFold", (w) => w.runFold(ANY, ANY)],
  ["runFightSetup", (w) => w.runFightSetup(ANY, ANY)],
  ["runScore", (w) => w.runScore(ANY, ANY)],
  ["runEmbers", (w) => w.runEmbers(ANY)],
  ["runMaxHp", (w) => w.runMaxHp(ANY, ANY)],
  ["runShopPrices", (w) => w.runShopPrices(ANY, ANY)],
  ["runLevelCost", (w) => w.runLevelCost(ANY)],
  ["runConstants", (w) => w.runConstants()],
  ["runSeed", (w) => w.runSeed(ANY)],
  ["runDailySeed", (w) => w.runDailySeed(ANY, ANY)],
  ["duosCreate", (w) => w.duosCreate(ANY)],
  ["duosBegin", (w) => w.duosBegin(ANY)],
  ["duosReduce", (w) => w.duosReduce(ANY, ANY)],
  ["duosLegalActions", (w) => w.duosLegalActions(ANY, ANY)],
  ["duosViewFor", (w) => w.duosViewFor(ANY, ANY)],
  ["host", (w) => w.practiceCall(ANY)],
  ["constants", (w) => w.practiceConstants()],
  ["aiToAct", (w) => w.aiToAct(ANY, ANY)],
  ["decide", (w) => w.decide(ANY, ANY, ANY, ANY)],
  ["lethalHint", (w) => w.lethalHint(ANY, ANY, ANY)],
  ["buildAiDeck", (w) => w.buildAiDeck(ANY)],
  ["chooseAction", (w) => w.chooseAction(ANY, ANY, ANY)],
  ["craftPreview", (w) => w.craftPreview(ANY, ANY)],
  ["aiCompetence", (w) => w.aiCompetence(ANY)],
  ["constants", (w) => w.aiConstants()],
  ["constants", (w) => w.dailyConstants()],
  ["engineTables", (w) => w.engineTables()],
  ["validateDeck", (w) => w.validator("validateDeck", ANY)],
  ["face", (w) => w.face(ANY)],
  ["gameLog", (w) => w.gameLog(ANY)],
  ["bots", (w) => w.bots(ANY)],
];

describe("before the module is loaded", () => {
  it("every wrapper throws an error that names it, before it asks the module anything", async () => {
    const wasm = await fresh();
    expect(wasm.wasmLoaded()).toBe(false);
    for (const [name, invoke] of WRAPPERS) {
      expect(thrown(() => invoke(wasm)).message, name).toBe(`the engine is not loaded: await loadWasm() before calling ${name}`);
    }
  });
});

// #9033: the hook `test/setup.ts` registers, so a test file that never calls the engine never loads it.
describe("a loader registered for tests", () => {
  /** A wrapper with a loader that loads it from bytes, as `test/setup.ts`'s does. */
  async function onDemand(bindings: Record<string, unknown> = {}) {
    const initSync = vi.fn();
    const wasm = await fresh({ initSync, ...bindings });
    const load = vi.fn(() => {
      wasm.loadWasmSync(new Uint8Array(0));
    });
    wasm.loadWasmOnDemandForTests(load);
    return { wasm, load, initSync };
  }

  it("#9033 a registered loader runs on the first call, once, and not on import", async () => {
    const { wasm, load, initSync } = await onDemand({ catalog_version: () => "v1" });
    expect(load).not.toHaveBeenCalled();
    expect(initSync).not.toHaveBeenCalled();

    expect(wasm.catalogVersion()).toBe("v1");
    expect(load).toHaveBeenCalledTimes(1);
    expect(wasm.catalogVersion()).toBe("v1");
    expect(wasm.wasmLoaded()).toBe(true);
    expect(load).toHaveBeenCalledTimes(1);
    expect(initSync).toHaveBeenCalledTimes(1);
  });

  it("#9033 wasmLoaded, whenWasmLoaded, loadWasm and loadWasmFrom each run the registered loader, and fetch nothing", async () => {
    const run = vi.fn();
    const entries: readonly (readonly [string, (wasm: Wasm) => unknown])[] = [
      ["wasmLoaded", (w) => expect(w.wasmLoaded()).toBe(true)],
      ["whenWasmLoaded", (w) => w.whenWasmLoaded(run)],
      ["loadWasm", (w) => w.loadWasm()],
      ["loadWasmFrom", (w) => w.loadWasmFrom({} as WebAssembly.Module)],
    ];
    const fetch = stubFetch(() => new Response("never asked", { status: 500 }));
    for (const [name, enter] of entries) {
      const initWasm = initFrom();
      const { wasm, load } = await onDemand({ default: initWasm });
      await enter(wasm);
      expect(load, name).toHaveBeenCalledTimes(1);
      expect(initWasm, name).not.toHaveBeenCalled();
    }
    expect(run).toHaveBeenCalledTimes(1);
    expect(fetch).not.toHaveBeenCalled();
  });

  it("#9033 a loader that throws is asked again by the next call, which reports its cause", async () => {
    const wasm = await fresh();
    const load = vi.fn(() => {
      throw new Error("ENOENT: jackioh_wasm_bg.wasm");
    });
    wasm.loadWasmOnDemandForTests(load);
    expect(thrown(() => wasm.catalogVersion()).message).toContain("ENOENT");
    expect(thrown(() => wasm.catalogVersion()).message).toContain("ENOENT");
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("#9033 a wrapper imported afresh has no loader and still names the call it refuses", async () => {
    const { load } = await onDemand();
    const wasm = await fresh();
    expect(wasm.wasmLoaded()).toBe(false);
    expect(thrown(() => wasm.catalogVersion()).message).toBe(
      "the engine is not loaded: await loadWasm() before calling catalogVersion",
    );
    expect(load).not.toHaveBeenCalled();
  });
});

describe("loading", () => {
  it("runs what waits for the module once it loads from bytes, anything later at once, and loads once", async () => {
    const initSync = vi.fn();
    const init = vi.fn();
    const wasm = await fresh({ initSync, init });
    const early = vi.fn();
    wasm.whenWasmLoaded(early);
    expect(early).not.toHaveBeenCalled();

    const bytes = new Uint8Array(0);
    wasm.loadWasmSync(bytes);
    expect(wasm.wasmLoaded()).toBe(true);
    expect(initSync).toHaveBeenCalledWith({ module: bytes });
    expect(init).toHaveBeenCalledTimes(1);
    expect(early).toHaveBeenCalledTimes(1);

    const late = vi.fn();
    wasm.whenWasmLoaded(late);
    expect(late).toHaveBeenCalledTimes(1);

    wasm.loadWasmSync(bytes);
    expect(initSync).toHaveBeenCalledTimes(1);
    expect(init).toHaveBeenCalledTimes(1);
    expect(early).toHaveBeenCalledTimes(1);
  });

  it("#3183 downloads the compressed module once, hands the Worker's answer on as it is, and initialises it once", async () => {
    const response = new Response(new Uint8Array([0, 97, 115, 109]), {
      headers: { "Content-Type": "application/wasm", "Content-Encoding": "br" },
    });
    const fetch = stubFetch(() => response);
    let received: Response | undefined;
    const initWasm = initFrom((handed) => {
      received = handed;
    });
    const init = vi.fn();
    const wasm = await fresh({ default: initWasm, init });

    const first = wasm.loadWasm();
    expect(wasm.loadWasm()).toBe(first);
    await first;
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(String(fetch.mock.calls[0]?.[0])).toContain("/jackioh_wasm_bg.wasm.br");
    expect(received).toBe(response);
    expect(init).toHaveBeenCalledTimes(1);
    expect(wasm.wasmLoaded()).toBe(true);

    await wasm.loadWasm();
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(initWasm).toHaveBeenCalledTimes(1);
  });

  it("#6128 a browser without compileStreaming compiles the whole download, once", async () => {
    const bytes = new Uint8Array([0, 97, 115, 109]);
    stubFetch(() => new Response(bytes, { headers: { "Content-Type": "application/wasm" } }));
    const initWasm = vi.fn(() => Promise.resolve());
    const wasm = await fresh({ default: initWasm });
    const compiled = {} as WebAssembly.Module;
    const compile = vi.fn((_source: ArrayBuffer) => Promise.resolve(compiled));
    vi.stubGlobal("WebAssembly", { compile });

    await wasm.loadWasm();
    expect(compile).toHaveBeenCalledTimes(1);
    expect(new Uint8Array(compile.mock.calls[0]?.[0] ?? new ArrayBuffer(0))).toEqual(bytes);
    expect(initWasm).toHaveBeenCalledWith({ module_or_path: compiled });
    expect(wasm.wasmLoaded()).toBe(true);
  });

  it("#6128 a compiled module handed over while a load is underway waits on that load and starts none", async () => {
    let finish = (): void => undefined;
    const initWasm = vi.fn(
      (_options: { module_or_path: WebAssembly.Module }) =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    );
    const wasm = await fresh({ default: initWasm });
    const first = {} as WebAssembly.Module;

    const underway = wasm.loadWasmFrom(first);
    const second = wasm.loadWasmFrom({} as WebAssembly.Module);
    expect(second).toBe(underway);
    finish();
    await second;
    expect(initWasm).toHaveBeenCalledTimes(1);
    expect(initWasm.mock.calls[0]?.[0].module_or_path).toBe(first);
  });

  it("#4714 the boot's download asks for a low priority, and a screen's load waits on it rather than fetch again", async () => {
    const fetch = stubFetch(() => new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } }));
    const init = vi.fn();
    const wasm = await fresh({ default: initFrom(), init });

    wasm.startWasmLoad();
    await wasm.loadWasm("high");
    expect(BOOT_MODULE_FETCH_PRIORITY).toBe("low");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(String(fetch.mock.calls[0]?.[0])).toContain("/jackioh_wasm_bg.wasm.br");
    expect(fetch.mock.calls[0]?.[1]).toEqual({ priority: BOOT_MODULE_FETCH_PRIORITY, signal: expect.any(AbortSignal) });
    expect(init).toHaveBeenCalledTimes(1);
    expect(wasm.wasmLoaded()).toBe(true);
  });

  it("#4714 a download the boot did not start, or one after it failed, asks at its caller's priority", async () => {
    let status = 503;
    const fetch = stubFetch(() =>
      status === 200
        ? new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } })
        : new Response("down", { status, statusText: "Service Unavailable" }),
    );
    const wasm = await fresh({ default: initFrom() });

    // The boot's download fails, and a screen's load asked meanwhile shares it and fails with it.
    wasm.startWasmLoad();
    expect((await failure(wasm.loadWasm())).message).toContain("503");
    status = 200;
    await wasm.loadWasm();
    expect(wasm.wasmLoaded()).toBe(true);
    expect(fetch.mock.calls.map((call) => call[1])).toEqual([
      { priority: BOOT_MODULE_FETCH_PRIORITY, signal: expect.any(AbortSignal) },
      { priority: "auto", signal: expect.any(AbortSignal) },
    ]);
  });

  it("R9647000 Play before the engine has started loads it at once, with one download the page's readers join", async () => {
    const fetch = stubFetch(() => new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } }));
    const init = vi.fn();
    const wasm = await fresh({ default: initFrom(), init });
    const { engineHold } = await import("./bootHold.ts");
    engineHold.hold();
    // The fan, which waits for the hold, and then what the played screen's gate asks.
    const fan = new Promise<void>((resolve, reject) => {
      engineHold.whenReleased(() => {
        wasm.loadWasm().then(resolve, reject);
      });
    });
    expect(fetch).not.toHaveBeenCalled();

    await Promise.all([wasm.loadWasm(), fan]);
    wasm.startWasmLoad();
    expect(engineHold.held()).toBe(false);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch.mock.calls[0]?.[1]).toMatchObject({ priority: "auto" });
    expect(init).toHaveBeenCalledTimes(1);
  });

  it("#4714 the boot starts its download through startWasmLoad, never a bare loadWasm()", () => {
    const source = (path: string): string => readFileSync(join(dirname(fileURLToPath(import.meta.url)), path), "utf8");
    const main = source("../main.tsx");
    // The mount, the module's side effect, runs last in the file.
    const at = main.indexOf('if (import.meta.env.MODE !== "test") {');
    expect(at).toBeGreaterThan(0);
    const boot = main.slice(at);
    expect(boot).toContain("startEngineAtBoot(");
    expect(boot).not.toContain("loadWasm()");
    // R9647000: which start each route has (`engineStart.test.ts`).
    const start = source("engineStart.ts");
    const code = start.slice(start.indexOf("function startFromLanding"));
    expect(code).toContain("startWasmLoad();");
    expect(code).not.toContain("loadWasm()");
  });

  it("#3183 gives the wasm type to a module a static server sends with its encoding and no type", async () => {
    const bytes = new Uint8Array([0, 97, 115, 109]);
    const response = new Response(bytes, { headers: { "Content-Encoding": "br" } });
    stubFetch(() => response);
    let received: Response | undefined;
    const wasm = await fresh({
      default: initFrom((handed) => {
        received = handed;
      }),
    });

    await wasm.loadWasm();
    expect(received).toBeInstanceOf(Response);
    expect(received).not.toBe(response);
    expect(received?.headers.get("Content-Type")).toBe("application/wasm");
    expect(new Uint8Array((await received?.arrayBuffer()) ?? new ArrayBuffer(0))).toEqual(bytes);
  });

  it("#3183 refuses a module that arrived still compressed, drops its body, says why, and tries again on the next call", async () => {
    const response = new Response(new Uint8Array([1, 2, 3]));
    const body = response.body;
    if (body === null) throw new Error("a response of bytes has a body");
    const cancel = vi.spyOn(body, "cancel");
    const fetch = stubFetch(() => response);
    const wasm = await fresh({ default: initFrom() });

    const error = await failure(wasm.loadWasm());
    const url = String(fetch.mock.calls[0]?.[0]);
    expect(error.message).toBe(
      `the engine arrived still compressed from '${url}': the site Worker must serve /assets/*.wasm-*.br with Content-Encoding: br (wrangler.jsonc run_worker_first, apps/edge)`,
    );
    expect(cancel).toHaveBeenCalledTimes(1);
    expect(wasm.wasmLoaded()).toBe(false);

    await failure(wasm.loadWasm());
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("names the status and the URL of a fetch that failed", async () => {
    const fetch = stubFetch(() => new Response("missing", { status: 404, statusText: "Not Found" }));
    const wasm = await fresh({ default: initFrom() });
    const error = await failure(wasm.loadWasm());
    expect(error.message).toBe(`failed to fetch the engine: 404 Not Found fetching '${String(fetch.mock.calls[0]?.[0])}'`);
  });

  it("#7680 a download that never answers rejects at the timeout, aborts its signal, and fetches again on retry", async () => {
    vi.useFakeTimers();
    try {
      const signals: AbortSignal[] = [];
      const fetch = vi.fn((_input: URL, init?: RequestInit) => {
        if (init?.signal != null) signals.push(init.signal);
        return new Promise<Response>(() => {});
      });
      vi.stubGlobal("fetch", fetch);
      const wasm = await fresh({ default: initFrom() });

      const first = failure(wasm.loadWasm());
      await vi.advanceTimersByTimeAsync(ENGINE_DOWNLOAD_TIMEOUT_MS);
      const error = await first;
      expect(error.message).toContain("timed out");
      expect(fetch).toHaveBeenCalledTimes(1);
      expect(signals).toHaveLength(1);
      expect(signals[0]?.aborted).toBe(true);
      expect(wasm.wasmLoaded()).toBe(false);

      const second = failure(wasm.loadWasm());
      await vi.advanceTimersByTimeAsync(ENGINE_DOWNLOAD_TIMEOUT_MS);
      await second;
      expect(fetch).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("#7925 a download that sends no headers rejects with FetchTimeoutError even when fetch rejects on abort", async () => {
    vi.useFakeTimers();
    try {
      vi.stubGlobal(
        "fetch",
        vi.fn((_input: URL, init?: RequestInit) => {
          const signal = init?.signal;
          if (signal == null) throw new Error("no signal");
          return new Promise<Response>((_resolve, reject) => {
            signal.addEventListener("abort", () => {
              reject(signal.reason);
            });
          });
        }),
      );
      const wasm = await fresh({ default: initFrom() });

      const first = failure(wasm.loadWasm());
      await vi.advanceTimersByTimeAsync(ENGINE_DOWNLOAD_TIMEOUT_MS);
      // `fresh` reloads the modules, so the class is not the one imported here: the name tells it from an AbortError.
      expect((await first).name).toBe("FetchTimeoutError");
    } finally {
      vi.useRealTimers();
    }
  });

  it("#7680 a fast download compiles exactly as before, with one fetch and no timer left", async () => {
    vi.useFakeTimers();
    try {
      const fetch = stubFetch(() => new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } }));
      const wasm = await fresh({ default: initFrom() });

      await wasm.loadWasm();
      expect(fetch).toHaveBeenCalledTimes(1);
      expect(wasm.wasmLoaded()).toBe(true);
      expect(vi.getTimerCount(), "the timeout is cleared").toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  /** A module body the test feeds, and a `compileStreaming` that reads it to its end as a browser's does. */
  async function streaming(compiling: Promise<void> = Promise.resolve()) {
    let source!: ReadableStreamDefaultController<Uint8Array>;
    const signals: AbortSignal[] = [];
    const fetch = vi.fn((_input: URL, init?: RequestInit) => {
      if (init?.signal != null) signals.push(init.signal);
      const body = new ReadableStream<Uint8Array>({
        start(controller) {
          source = controller;
        },
      });
      return Promise.resolve(new Response(body, { headers: { "Content-Type": "application/wasm" } }));
    });
    vi.stubGlobal("fetch", fetch);
    const wasm = await fresh({ default: vi.fn(() => Promise.resolve()) });
    let received = 0;
    vi.mocked(WebAssembly.compileStreaming).mockImplementation(async (from) => {
      received = (await (await from).arrayBuffer()).byteLength;
      await compiling;
      return {} as WebAssembly.Module;
    });
    return {
      wasm,
      fetch,
      signals,
      received: () => received,
      push: () => {
        source.enqueue(new Uint8Array(4));
      },
      end: () => {
        source.close();
      },
    };
  }

  it("R9520000 a module that arrives over 60 seconds loads with one fetch and no timer left", async () => {
    vi.useFakeTimers();
    try {
      const load = await streaming();
      const loading = load.wasm.loadWasm();
      for (let i = 0; i < 20; i += 1) {
        await vi.advanceTimersByTimeAsync(3_000);
        load.push();
      }
      load.end();
      await loading;
      expect(load.fetch).toHaveBeenCalledTimes(1);
      expect(load.received()).toBe(80);
      expect(load.wasm.wasmLoaded()).toBe(true);
      expect(vi.getTimerCount(), "the timeout is cleared").toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("R9520000 a module body that stops rejects at ENGINE_LOAD_TIMEOUT_MS, aborts its signal and is fetched again on retry", async () => {
    vi.useFakeTimers();
    try {
      const load = await streaming();
      const first = failure(load.wasm.loadWasm());
      await vi.advanceTimersByTimeAsync(0);
      load.push();
      await vi.advanceTimersByTimeAsync(ENGINE_LOAD_TIMEOUT_MS - 1);
      expect(load.signals[0]?.aborted, "1 ms left of the total limit").toBe(false);
      await vi.advanceTimersByTimeAsync(1);
      const error = await first;
      expect(error.name).toBe("FetchTimeoutError");
      expect(error.message).toContain(`${String(ENGINE_LOAD_TIMEOUT_MS)} ms`);
      expect(load.signals[0]?.aborted).toBe(true);
      expect(vi.getTimerCount(), "the timeout is cleared").toBe(0);

      const second = load.wasm.loadWasm();
      await vi.advanceTimersByTimeAsync(0);
      load.end();
      await second;
      expect(load.fetch).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("R9520000 a compile that outlasts ENGINE_DOWNLOAD_TIMEOUT_MS after the body is in still loads", async () => {
    vi.useFakeTimers();
    try {
      let compiled: () => void = () => undefined;
      const load = await streaming(
        new Promise<void>((resolve) => {
          compiled = resolve;
        }),
      );
      const loading = load.wasm.loadWasm();
      await vi.advanceTimersByTimeAsync(0);
      load.end();
      await vi.advanceTimersByTimeAsync(3 * ENGINE_DOWNLOAD_TIMEOUT_MS);
      expect(load.wasm.wasmLoaded(), "the body is in and the compile still runs").toBe(false);
      compiled();
      await loading;
      expect(load.wasm.wasmLoaded()).toBe(true);
      expect(vi.getTimerCount(), "the timeout is cleared").toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("refuses an answer with no body, whatever its type", async () => {
    const fetch = stubFetch(() => new Response(null, { status: 200, statusText: "OK", headers: { "Content-Type": "application/wasm" } }));
    const wasm = await fresh({ default: initFrom() });
    const error = await failure(wasm.loadWasm());
    expect(error.message).toBe(`failed to fetch the engine: 200 OK fetching '${String(fetch.mock.calls[0]?.[0])}'`);
    expect(wasm.wasmLoaded()).toBe(false);
  });

  it("initialises the module once when a load from bytes lands while a download is in flight", async () => {
    stubFetch(() => new Response(new Uint8Array([0]), { headers: { "Content-Type": "application/wasm" } }));
    let finish: () => void = () => undefined;
    const gate = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const init = vi.fn();
    const wasm = await fresh({
      default: vi.fn(async (_options: { module_or_path: Compiled }): Promise<void> => {
        await gate;
      }),
      init,
    });

    const download = wasm.loadWasm();
    wasm.loadWasmSync(new Uint8Array(0));
    expect(init).toHaveBeenCalledTimes(1);
    finish();
    await download;
    expect(init).toHaveBeenCalledTimes(1);
  });
});

describe("#6128 the practice worker's module", () => {
  it("#6128 keeps the module the download compiled, and instantiates that one", async () => {
    const response = new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } });
    stubFetch(() => response);
    const initWasm = vi.fn((_options: { module_or_path: unknown }) => Promise.resolve());
    const wasm = await fresh({ default: initWasm });

    expect(wasm.compiledWasm()).toBeNull();
    await wasm.loadWasm();
    const module = wasm.compiledWasm() as unknown as Compiled | null;
    expect(module?.compiledFrom).toBe(response);
    expect(initWasm).toHaveBeenCalledWith({ module_or_path: module });
  });

  it("#6128 loadWasmFrom instantiates a handed module and fetches nothing", async () => {
    const fetch = stubFetch(() => new Response(null, { status: 500 }));
    const initWasm = vi.fn((_options: { module_or_path: unknown }) => Promise.resolve());
    const init = vi.fn();
    const wasm = await fresh({ default: initWasm, init });
    const handed = { handed: true } as unknown as WebAssembly.Module;

    await wasm.loadWasmFrom(handed);
    expect(fetch).not.toHaveBeenCalled();
    expect(initWasm).toHaveBeenCalledExactlyOnceWith({ module_or_path: handed });
    expect(init).toHaveBeenCalledTimes(1);
    expect(wasm.wasmLoaded()).toBe(true);
    expect(wasm.compiledWasm()).toBe(handed);
  });

  it("#6128 loadWasmFrom with no module, or one that fails to instantiate, downloads it once as before", async () => {
    const fetch = stubFetch(() => new Response(new Uint8Array([0, 97, 115, 109]), { headers: { "Content-Type": "application/wasm" } }));
    const none = await fresh({ default: initFrom() });
    await none.loadWasmFrom(null);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(none.wasmLoaded()).toBe(true);

    fetch.mockClear();
    const handed = { handed: true } as unknown as WebAssembly.Module;
    const initWasm = vi.fn((options: { module_or_path: unknown }) =>
      options.module_or_path === handed ? Promise.reject(new Error("not this one")) : Promise.resolve(),
    );
    const failing = await fresh({ default: initWasm });
    await failing.loadWasmFrom(handed);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(failing.wasmLoaded()).toBe(true);
  });
});

describe("a call", () => {
  it("names a panic, keeping the trap as its cause", async () => {
    const trap = new WebAssembly.RuntimeError("unreachable");
    const wasm = await loaded({
      create_game: () => {
        throw trap;
      },
    });
    const error = thrown(() => wasm.createGame(ANY));
    expect(error.message).toBe("the engine panicked in createGame (the console has its message): unreachable");
    expect(error.cause).toBe(trap);
  });

  it("passes any other error on as it is", async () => {
    const refusal = new Error("a deck the engine refuses");
    const wasm = await loaded({
      create_game: () => {
        throw refusal;
      },
    });
    expect(thrown(() => wasm.createGame(ANY))).toBe(refusal);
  });
});

describe("what crosses", () => {
  const input = { seed: "input" } as unknown as GameState;
  const next = { seed: "next" };
  const event = { type: "turnStarted" };

  it("sends a state behind its mark, and hands back what the module answers when it accepts, a null error dropped", async () => {
    const beginGame = vi.fn((_state: string) => JSON.stringify({ state: next, events: [event], error: null }));
    const wasm = await loaded({ begin_game: beginGame });
    expect(wasm.beginGame(input)).toStrictEqual({ state: next, events: [event] });
    expect(beginGame).toHaveBeenCalledWith(JSON.stringify([" ", input]));
  });

  it("hands back the caller's own state and no events when the module refuses", async () => {
    const wasm = await loaded({
      reduce: (_state: string, _action: string) => JSON.stringify({ state: next, events: [event], error: "not your turn" }),
    });
    const result = wasm.reduce(input, ANY);
    expect(result).toStrictEqual({ state: input, events: [], error: "not your turn" });
    expect(result.state).toBe(input);
  });

  it("reads no seat to act as null", async () => {
    const seats = ["", "p2"];
    const wasm = await loaded({ seat_to_act: (_state: string) => seats.shift() });
    expect(wasm.seatToAct(input)).toBeNull();
    expect(wasm.seatToAct(input)).toBe("p2");
  });

  it("sends the sets to preview", async () => {
    const previewSets = vi.fn((_sets: string) => undefined);
    const wasm = await loaded({ preview_sets: previewSets });
    wasm.previewSets(["Meditative"]);
    expect(previewSets).toHaveBeenCalledWith(JSON.stringify(["Meditative"]));
  });
});

describe("#9462 the run's content", () => {
  /** Each run binding that takes a content: its name, where the content's text lands, and a call of its wrapper. */
  const RUN_CALLS: readonly (readonly [string, number, (wasm: Wasm, content: RunContent) => unknown])[] = [
    ["run_check_setup", 2, (w, content) => w.runCheckSetup(ANY, ANY, content)],
    ["run_slot_fill", 2, (w, content) => w.runSlotFill(ANY, ANY, content)],
    ["run_create", 2, (w, content) => w.runCreate(ANY, ANY, content)],
    ["run_reduce", 1, (w, content) => w.runReduce(ANY, content, ANY)],
    ["run_fold", 1, (w, content) => w.runFold(ANY, content)],
    ["run_fight_setup", 1, (w, content) => w.runFightSetup(ANY, content)],
    ["run_score", 1, (w, content) => w.runScore(ANY, content)],
    ["run_max_hp", 1, (w, content) => w.runMaxHp(ANY, content)],
    ["run_shop_prices", 1, (w, content) => w.runShopPrices(ANY, content)],
  ];

  /** A content that counts how often it is written out. */
  function counted(name: string) {
    const written = vi.fn(() => ({ name }));
    return { content: { toJSON: written } as unknown as RunContent, written, text: JSON.stringify({ name }) };
  }

  it("#9462 one content object is written out once across the nine run bindings", async () => {
    const bindings = Object.fromEntries(RUN_CALLS.map(([name]) => [name, vi.fn((..._args: string[]) => "null")]));
    const wasm = await loaded(bindings);
    const { content, written, text } = counted("first");

    for (const [, , invoke] of RUN_CALLS) invoke(wasm, content);

    expect(written).toHaveBeenCalledTimes(1);
    for (const [name, at] of RUN_CALLS) {
      expect(bindings[name]?.mock.calls.map((args) => args[at]), name).toEqual([text]);
    }
  });

  it("#9462 a different content object is written out afresh", async () => {
    const runScore = vi.fn((_state: string, _content: string) => "0");
    const wasm = await loaded({ run_score: runScore });
    const first = counted("first");
    const second = counted("second");

    for (const { content } of [first, second, second, first]) wasm.runScore(ANY, content);

    expect(first.written).toHaveBeenCalledTimes(1);
    expect(second.written).toHaveBeenCalledTimes(1);
    expect(runScore.mock.calls.map((args) => args[1])).toEqual([first.text, second.text, second.text, first.text]);
  });
});

describe("Duos", () => {
  const state = { duel: "both" } as unknown as DuosState;
  const next = { duel: "next" };
  const event = { type: "teamLifeChanged" };
  const sent = JSON.stringify([" ", state]);

  it("creates, begins, lists and views through the module, a state behind its mark", async () => {
    const created = { duel: "created" };
    const view = { seat: "b2" };
    const bindings = {
      duos_create: vi.fn((_args: string) => JSON.stringify(created)),
      duos_begin: vi.fn((_state: string) => JSON.stringify({ state: next, events: [event] })),
      duos_legal_actions: vi.fn((_state: string, _seat: string) => JSON.stringify([{ type: "pass" }])),
      duos_view_for: vi.fn((_state: string, _seat: string) => JSON.stringify(view)),
    };
    const wasm = await loaded(bindings);
    const args = { seed: "duos", decks: { a1: [], a2: [], b1: [], b2: [] } };

    expect(wasm.duosCreate(args)).toStrictEqual(created);
    expect(bindings.duos_create).toHaveBeenCalledWith(JSON.stringify(args));
    expect(wasm.duosBegin(state)).toStrictEqual({ state: next, events: [event] });
    expect(bindings.duos_begin).toHaveBeenCalledWith(sent);
    expect(wasm.duosLegalActions(state, "a1")).toStrictEqual([{ type: "pass" }]);
    expect(bindings.duos_legal_actions).toHaveBeenCalledWith(sent, "a1");
    expect(wasm.duosViewFor(state, "b2")).toStrictEqual(view);
    expect(bindings.duos_view_for).toHaveBeenCalledWith(sent, "b2");
  });

  it("hands back the caller's own state and no events on a refusal, and drops a null error", async () => {
    const answers = [
      JSON.stringify({ state: next, events: [event], error: "not your turn" }),
      JSON.stringify({ state: next, events: [event], error: null }),
    ];
    const duosReduce = vi.fn((_state: string, _action: string) => answers.shift());
    const wasm = await loaded({ duos_reduce: duosReduce });

    const refused = wasm.duosReduce(state, ANY);
    expect(refused).toStrictEqual({ state, events: [], error: "not your turn" });
    expect(refused.state).toBe(state);
    expect(wasm.duosReduce(state, ANY)).toStrictEqual({ state: next, events: [event] });
    expect(duosReduce.mock.calls[0]?.[0]).toBe(sent);
  });
});

describe("the loaded module", () => {
  /** A game of one dealt deck for each seat, as `createGame` answers it, before it begins. */
  function game(): GameState {
    const { deck } = buildAiDeck({ rngSeed: "wasm-index", rngCursor: 0, size: DECK_SIZE });
    return createGame({ seed: "wasm-index", decks: [deck, deck] });
  }

  it("reads each seat as played by the player who began in it while no Glitch has swapped them", () => {
    const state = game();
    expect(seatPlayedBy(state, "p1")).toBe("p1");
    expect(seatPlayedBy(state, "p2")).toBe("p2");
  });

  it("reads the run's content at the build's own catalog version, and none at a version it does not carry", () => {
    expect(runContentAt(catalogVersion())).toStrictEqual(runContent());
    expect(runContentAt("no-such-version")).toBeNull();
  });
});
