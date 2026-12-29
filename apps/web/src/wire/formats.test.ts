// R6371000: the Format pick as the client reads it: the engine's table, never restated here.

import { describe, expect, it, vi } from "vitest";

import { FORMAT_TABLE, SHIPPED_SETS } from "./engineConfig.ts";
import {
  FORMAT_ALL,
  FORMAT_RANDOM,
  LEAN_NEWEST,
  formatField,
  formatPicks,
  formatSets,
  isFormat,
  isFormatPick,
  leanInFormat,
  newestInFormat,
} from "./index.ts";

describe("R6371000 the format table as the picker reads it", () => {
  it("R6371000 a pick is all, random or a format of the table, and nothing else", () => {
    expect(isFormatPick(FORMAT_ALL)).toBe(true);
    expect(isFormatPick(FORMAT_RANDOM)).toBe(true);
    for (const row of FORMAT_TABLE) {
      expect(isFormatPick(row.format)).toBe(true);
      expect(isFormat(row.format)).toBe(true);
    }
    for (const junk of ["Core", "", "ALL", null, undefined, 3]) expect(isFormatPick(junk)).toBe(false);
    expect(isFormat(FORMAT_ALL)).toBe(false);
    expect(formatPicks()).toEqual([FORMAT_RANDOM, ...FORMAT_TABLE.map((row) => row.format)]);
  });

  it("R6371000 the two picks that name no format are all and random", async () => {
    vi.resetModules();
    const fresh = await import("./formats.ts");
    expect([fresh.FORMAT_ALL, fresh.FORMAT_RANDOM]).toEqual(["all", "random"]);
    expect([FORMAT_ALL, FORMAT_RANDOM]).toEqual(["all", "random"]);
  });

  it("R6371000 all is the absent value: a request carries format only for another pick", () => {
    expect(formatField(FORMAT_ALL)).toEqual({});
    expect(formatField("core")).toEqual({ format: "core" });
    expect(formatField(FORMAT_RANDOM)).toEqual({ format: "random" });
  });

  it("R6371000 newest in a format is the last shipped set it holds (R6368000)", () => {
    expect(newestInFormat("core")).toBe("Core");
    expect(newestInFormat("classic")).toBe("Classic+");
    expect(newestInFormat("meditative")).toBe("Meditative+");
    expect(newestInFormat("stinkyscape")).toBe("Stinkyscape++");
    expect(newestInFormat("vainglorious")).toBe("Vainglorious+");
    // No one format is known for all sets or a random one.
    expect(newestInFormat(FORMAT_ALL)).toBeNull();
    expect(newestInFormat(FORMAT_RANDOM)).toBeNull();
    for (const row of FORMAT_TABLE) {
      const newest = newestInFormat(row.format);
      expect(newest === null ? false : row.sets.includes(newest)).toBe(true);
    }
  });

  it("R10232000 Vainglorious is offered last, with its two sets and no other", () => {
    expect(formatPicks().at(-1)).toBe("vainglorious");
    expect(formatSets("vainglorious")).toEqual(["Vainglorious", "Vainglorious+"]);
    expect(leanInFormat("Core", "vainglorious")).toBeNull();
  });

  it("R6371000 a lean outside the format reads as none, and all or random filter nothing", () => {
    expect(formatSets("core")).toEqual(["Core"]);
    expect(leanInFormat("Classic", "core")).toBeNull();
    expect(leanInFormat("Core", "core")).toBe("Core");
    expect(leanInFormat("Stinkyscape", "classic")).toBeNull();
    expect(leanInFormat(LEAN_NEWEST, "core")).toBe(LEAN_NEWEST);
    expect(leanInFormat(null, "core")).toBeNull();
    for (const set of SHIPPED_SETS) {
      expect(leanInFormat(set, FORMAT_ALL)).toBe(set);
      expect(leanInFormat(set, FORMAT_RANDOM)).toBe(set);
    }
  });
});
