// The shared boot of `EngineGate` and `useEngineLoad` (#778, #4222, #7429): the module and the scene tables, once
// per attempt, with the live guard. The downloads are mocked so each outcome can be forced.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { loadWasm, loadSceneData, wasmLoaded, sceneDataReady } = vi.hoisted(() => ({
  loadWasm: vi.fn<() => Promise<void>>(),
  loadSceneData: vi.fn<() => Promise<void>>(),
  wasmLoaded: vi.fn<() => boolean>(),
  sceneDataReady: vi.fn<() => boolean>(),
}));

vi.mock("./index.ts", () => ({ loadWasm, wasmLoaded }));
vi.mock("../cards/art/sceneLoader.ts", () => ({ loadSceneData, sceneDataReady }));

import { engineLoaded, startEngineLoad } from "./loadGate.ts";

/** Lets the promise chain behind `Promise.all(...).then(...)` run. */
const flush = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  loadWasm.mockReset().mockResolvedValue(undefined);
  loadSceneData.mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("startEngineLoad", () => {
  it("ready after both downloads resolve", async () => {
    const settle = vi.fn();
    startEngineLoad(settle);
    await flush();
    expect(settle).toHaveBeenCalledTimes(1);
    expect(settle).toHaveBeenCalledWith("ready");
  });

  it("failed when the module rejects, logging the cause once", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const cause = new Error("module offline");
    loadWasm.mockRejectedValue(cause);
    const settle = vi.fn();
    startEngineLoad(settle);
    await flush();
    expect(settle).toHaveBeenCalledTimes(1);
    expect(settle).toHaveBeenCalledWith("failed");
    expect(error).toHaveBeenCalledTimes(1);
    expect(error).toHaveBeenCalledWith("the engine's WebAssembly module or the scene tables did not load", cause);
  });

  it("failed when the scene tables reject", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    loadSceneData.mockRejectedValue(new Error("chunk offline"));
    const settle = vi.fn();
    startEngineLoad(settle);
    await flush();
    expect(settle).toHaveBeenCalledTimes(1);
    expect(settle).toHaveBeenCalledWith("failed");
  });

  it("never calls back once cancelled", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const settle = vi.fn();
    startEngineLoad(settle)();
    loadWasm.mockRejectedValue(new Error("late"));
    startEngineLoad(settle)();
    await flush();
    expect(settle).not.toHaveBeenCalled();
    expect(error).not.toHaveBeenCalled();
  });

  it("a second start asks both downloads again", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    loadWasm.mockRejectedValueOnce(new Error("first try"));
    const settle = vi.fn();
    startEngineLoad(settle);
    await flush();
    expect(settle).toHaveBeenLastCalledWith("failed");
    expect(loadWasm).toHaveBeenCalledTimes(1);
    expect(loadSceneData).toHaveBeenCalledTimes(1);

    startEngineLoad(settle);
    await flush();
    expect(loadWasm).toHaveBeenCalledTimes(2);
    expect(loadSceneData).toHaveBeenCalledTimes(2);
    expect(settle).toHaveBeenLastCalledWith("ready");
  });
});

describe("engineLoaded", () => {
  it("is true only when both the module and the scene tables are in", () => {
    for (const [module, tables] of [[false, false], [true, false], [false, true]] as const) {
      wasmLoaded.mockReturnValue(module);
      sceneDataReady.mockReturnValue(tables);
      expect(engineLoaded()).toBe(false);
    }
    wasmLoaded.mockReturnValue(true);
    sceneDataReady.mockReturnValue(true);
    expect(engineLoaded()).toBe(true);
  });
});
