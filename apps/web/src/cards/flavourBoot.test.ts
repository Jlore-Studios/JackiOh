// #6128: the boot starts the flavour sidecar once the engine's module is in, not beside its download.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, vi } from "vitest";

import { flavourAskedForTests, flavourNow, loadFlavourAfter } from "./flavour.ts";

const MAIN = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../main.tsx"), "utf8");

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
    expect(MAIN).toContain("loadFlavourAfter(whenWasmLoaded);");
    expect(MAIN).not.toMatch(/\bloadFlavour\(/u);
  });
});
