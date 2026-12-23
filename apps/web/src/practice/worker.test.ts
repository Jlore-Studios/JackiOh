// #6128: the practice worker waits for the page's handoff, then loads the engine from the module it was handed.

import { afterAll, describe, expect, it, vi } from "vitest";

import { settle } from "../test/settle.ts";
import type { PracticeResponse } from "./protocol.ts";

const COMPILED = { compiled: true } as unknown as WebAssembly.Module;
const handed = vi.hoisted(() => ({ calls: [] as unknown[], fail: false }));

vi.mock("../wasm/index.ts", async (actual) => {
  const real = await actual<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    // test/setup.ts has the module in, so the load resolves at once; the argument is what is checked.
    loadWasmFrom: (module: WebAssembly.Module | null) => {
      handed.calls.push(module);
      return handed.fail ? Promise.reject(new Error("the module did not download")) : real.loadWasmFrom(module);
    },
  };
});

type Scope = {
  onmessage: ((event: { data: unknown }) => void) | null;
  postMessage(message: PracticeResponse): void;
};

const posted: PracticeResponse[] = [];
const scope: Scope = {
  onmessage: null,
  postMessage: (message) => {
    posted.push(message);
  },
};
vi.stubGlobal("self", scope);
await import("./practice.worker.ts");

afterAll(() => {
  vi.unstubAllGlobals();
});

describe("#6128 the practice worker's engine handoff", () => {
  it("#6128 answers no request before the handoff, then loads from the handed module and answers in order", async () => {
    scope.onmessage?.({ data: { id: 1, type: "debug" } });
    await settle({ macrotasks: 20, act: false });
    expect(handed.calls).toEqual([]);
    expect(posted).toEqual([]);

    scope.onmessage?.({ data: { type: "engine", module: COMPILED } });
    await vi.waitFor(() => {
      expect(posted.map((response) => response.id)).toEqual([1]);
    });
    expect(handed.calls).toEqual([COMPILED]);
  });
});

describe("R8807000 a worker whose engine does not load", () => {
  it("R8807000 an engine that does not load fails a resume unmarked", async () => {
    handed.fail = true;
    posted.length = 0;
    // A second worker: its own module instance, on the same scope.
    vi.resetModules();
    await import("./practice.worker.ts");

    scope.onmessage?.({ data: { type: "engine", module: COMPILED } });
    const config = { seed: "r8807000", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } };
    scope.onmessage?.({ data: { id: 1, type: "resume", config } });
    await vi.waitFor(() => {
      expect(posted).toHaveLength(1);
    });
    expect(posted[0]).toStrictEqual({
      id: 1,
      type: "failed",
      message: "the practice engine could not be loaded: the module did not download",
    });
  });
});
