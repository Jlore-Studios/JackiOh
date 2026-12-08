// #6128: the practice worker waits for the page's handoff, then loads the engine from the module it was handed.

import { afterAll, describe, expect, it, vi } from "vitest";

import type { PracticeResponse } from "./protocol.ts";

const COMPILED = { compiled: true } as unknown as WebAssembly.Module;
const handed = vi.hoisted(() => ({ calls: [] as unknown[] }));

vi.mock("../wasm/index.ts", async (actual) => {
  const real = await actual<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    // test/setup.ts has the module in, so the real load resolves at once; the argument is what is checked.
    loadWasmFrom: (module: WebAssembly.Module | null) => {
      handed.calls.push(module);
      return real.loadWasmFrom(module);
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

async function settle(): Promise<void> {
  for (let i = 0; i < 20; i += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

describe("#6128 the practice worker's engine handoff", () => {
  it("#6128 answers no request before the handoff, then loads from the handed module and answers in order", async () => {
    scope.onmessage?.({ data: { id: 1, type: "debug" } });
    await settle();
    expect(handed.calls).toEqual([]);
    expect(posted).toEqual([]);

    scope.onmessage?.({ data: { type: "engine", module: COMPILED } });
    await vi.waitFor(() => {
      expect(posted.map((response) => response.id)).toEqual([1]);
    });
    expect(handed.calls).toEqual([COMPILED]);
  });
});
