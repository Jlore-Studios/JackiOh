// The dashboard's hash: the tab id, and the Players tab's `?name=` a Live seat's link fills (#6080).

import { describe, expect, it } from "vitest";

import { playersHref, playersNameOfHash, tabIdOfHash } from "./hash.ts";

describe("hash", () => {
  it("names the tab with or without the leading slash, its query left off", () => {
    expect(tabIdOfHash("")).toBe("");
    expect(tabIdOfHash("#/live")).toBe("live");
    expect(tabIdOfHash("#audit")).toBe("audit");
    expect(tabIdOfHash("#/players?name=Ada%233")).toBe("players");
  });

  it("a Players link carries the name whole, a tag and spaces included", () => {
    for (const name of ["Ada#3", "Straße", "Max Power#12", "a&b=c?d"]) {
      const href = playersHref(name);
      expect(tabIdOfHash(href)).toBe("players");
      expect(playersNameOfHash(href)).toBe(name);
    }
    expect(playersHref("Ada#3")).toBe("#/players?name=Ada%233");
  });

  it("no name for a bare Players hash or another tab's", () => {
    expect(playersNameOfHash("#/players")).toBe("");
    expect(playersNameOfHash("#/live?name=Ada")).toBe("");
  });
});
