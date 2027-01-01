// #10770: the Jlards entries' warm starts all six chunks on mount, never while the browser
// asks to save data — and a saver-mode entry still loads when first opened.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  dockedShopChunk,
  handDealChunk,
  prefetchJlardsChunks,
  premoveMarksChunk,
  premoveStripChunk,
  purseChunk,
  resetJlardsChunksPrefetchForTests,
  shopSheetChunk,
} from "./jlardsChunks.ts";

const stubModule = { default: (): null => null };

function spyAllLoads(): ReturnType<typeof vi.spyOn>[] {
  return [
    vi.spyOn(dockedShopChunk, "load").mockResolvedValue(stubModule),
    vi.spyOn(shopSheetChunk, "load").mockResolvedValue(stubModule),
    vi.spyOn(purseChunk, "load").mockResolvedValue(stubModule),
    vi.spyOn(premoveStripChunk, "load").mockResolvedValue(stubModule),
    vi.spyOn(premoveMarksChunk, "load").mockResolvedValue(stubModule),
    vi.spyOn(handDealChunk, "load").mockResolvedValue(stubModule),
  ];
}

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  resetJlardsChunksPrefetchForTests();
});

afterEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  Reflect.deleteProperty(navigator, "connection");
  vi.restoreAllMocks();
  resetJlardsChunksPrefetchForTests();
});

describe("#10770 warming the Jlards entries", () => {
  it("#10770 a Jlards mount warms all six entry chunks once", () => {
    const loads = spyAllLoads();
    prefetchJlardsChunks();
    prefetchJlardsChunks();
    for (const load of loads) {
      expect(load).toHaveBeenCalledTimes(1);
    }
  });

  it("#10770 saver on starts none of the six chunks, and an entry still loads on open", () => {
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    const loads = spyAllLoads();
    prefetchJlardsChunks();
    for (const load of loads) {
      expect(load).not.toHaveBeenCalled();
    }
    void purseChunk.load();
    expect(loads[2]).toHaveBeenCalledTimes(1);
  });

  it("#10770 a saver-on warm does not poison a later warm", () => {
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    const loads = spyAllLoads();
    prefetchJlardsChunks();
    Reflect.deleteProperty(navigator, "connection");
    prefetchJlardsChunks();
    for (const load of loads) {
      expect(load).toHaveBeenCalledTimes(1);
    }
  });
});
