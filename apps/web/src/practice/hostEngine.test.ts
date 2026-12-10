// #6128: the worker host hands the practice worker the page's compiled engine module (`compiledWasm`), first.

import { afterEach, describe, expect, it, vi } from "vitest";

import { createPracticeHost } from "./host.ts";

/** Stand-ins for the page's compiled module, as `compiledWasm` returns it. */
const COMPILED = { compiled: true } as unknown as WebAssembly.Module;
const UNCLONEABLE = { uncloneable: true } as unknown as WebAssembly.Module;
const held = vi.hoisted(() => ({ module: null as unknown }));

vi.mock("../wasm/index.ts", async (actual) => ({
  ...(await actual<object>()),
  compiledWasm: () => held.module,
}));

class SpyWorker {
  static instances: SpyWorker[] = [];
  onmessage: unknown = null;
  onerror: unknown = null;
  onmessageerror: unknown = null;
  readonly posted: unknown[] = [];

  constructor() {
    SpyWorker.instances.push(this);
  }

  postMessage(message: unknown): void {
    // A browser that cannot clone a module throws, as structured cloning does.
    if ((message as { module?: unknown }).module === UNCLONEABLE) throw new DOMException("cannot clone", "DataCloneError");
    this.posted.push(message);
  }

  terminate(): void {}
}

function onlyWorker(): SpyWorker {
  expect(SpyWorker.instances).toHaveLength(1);
  const worker = SpyWorker.instances[0];
  if (worker === undefined) throw new Error("no worker was built");
  return worker;
}

afterEach(() => {
  SpyWorker.instances = [];
  held.module = null;
  vi.unstubAllGlobals();
});

describe("#6128 the practice worker is handed the page's compiled module", () => {
  it("#6128 hands the page's compiled module itself, before any request", async () => {
    vi.stubGlobal("Worker", SpyWorker);
    held.module = COMPILED;
    const host = createPracticeHost();
    expect(onlyWorker().posted).toEqual([{ type: "engine", module: COMPILED }]);
    void host.request({ type: "debug" });
    await Promise.resolve();
    expect(onlyWorker().posted[1]).toEqual({ id: expect.any(Number), type: "debug" });
    host.dispose();
  });

  it("#6128 a module the browser cannot clone is handed as null, so the worker loads its own", () => {
    vi.stubGlobal("Worker", SpyWorker);
    held.module = UNCLONEABLE;
    const host = createPracticeHost();
    expect(onlyWorker().posted).toEqual([{ type: "engine", module: null }]);
    host.dispose();
  });
});
