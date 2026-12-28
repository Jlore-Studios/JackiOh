// #6128: the boot (`main.tsx`, `wasm/engineStart.ts`) starts the flavour sidecar once the engine's module is in, not beside its download.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";

import { flavourAskedForTests, flavourNow, loadFlavourAfter } from "./flavour.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const MAIN = readFileSync(join(HERE, "../main.tsx"), "utf8");
const START = readFileSync(join(HERE, "../wasm/engineStart.ts"), "utf8");

describe("#6128 the flavour sidecar waits for the engine's module", () => {
  it("#6128 loadFlavourAfter starts no download until the engine says it is in, then starts it", async () => {
    const waiting: (() => void)[] = [];
    loadFlavourAfter((run) => {
      waiting.push(run);
    });
    expect(flavourAskedForTests()).toBe(false);
    expect(waiting).toHaveLength(1);

    waiting[0]?.();
    expect(flavourAskedForTests()).toBe(true);
    await vi.waitFor(() => {
      expect(flavourNow()).not.toBeNull();
    });
  });

  it("#6128 the boot hands the sidecar to whenWasmLoaded and never starts it beside the module", () => {
    expect(MAIN).toContain("startEngineAtBoot(");
    expect(START).toContain("loadFlavourAfter(whenWasmLoaded);");
    for (const boot of [MAIN, START]) expect(boot).not.toMatch(/\bloadFlavour\(/u);
  });
});
