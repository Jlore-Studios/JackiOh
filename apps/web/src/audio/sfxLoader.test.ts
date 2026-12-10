// #4428: the recipes load without waiting on the WASM module: its loader is mocked never to resolve.

import { afterEach, describe, expect, it, vi } from "vitest";

import { deferSfxForTests, loadSfx, onSfxLoaded, setSfxForTests, sfxNow } from "./sfxLoader.ts";

vi.mock("../wasm/index.ts", () => ({ loadWasm: () => new Promise<never>(() => {}) }));

afterEach(() => {
  setSfxForTests(null);
});

describe("#4428 the recipes load without the module", () => {
  it("#4428 the recipes load without waiting on the WebAssembly module", async () => {
    // The setup installs the recipes: empty them, so the load itself is proven.
    setSfxForTests(null);
    expect(sfxNow()).toBeNull();
    const recipes = await loadSfx();
    expect(sfxNow()).toBe(recipes);
    expect(Object.keys(recipes.SFX).length).toBeGreaterThan(0);
  });

  it("#4428 a listener hears the recipes once, and a late subscriber hears them at once", async () => {
    const early: unknown[] = [];
    const unsub = onSfxLoaded((recipes) => {
      early.push(recipes);
    });
    try {
      const recipes = await loadSfx();
      expect(early).toEqual([recipes]);
      const late: unknown[] = [];
      const unsubLate = onSfxLoaded((r) => {
        late.push(r);
      });
      try {
        expect(late).toEqual([recipes]);
      } finally {
        unsubLate();
      }
    } finally {
      unsub();
      setSfxForTests(null);
    }
  });

  it("#4428 deferring empties the recipes until they resolve", async () => {
    const deferred = deferSfxForTests();
    try {
      expect(sfxNow()).toBeNull();
      const pending = loadSfx();
      const recipes = await import("./sfx.ts");
      deferred.resolve(recipes);
      expect(await pending).toBe(recipes);
      expect(sfxNow()).toBe(recipes);
    } finally {
      setSfxForTests(null);
    }
  });
});
