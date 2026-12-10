// The tab registry: one file per tab, Overview first, fixed tabs after.

import { describe, expect, it } from "vitest";

import { tabs } from "./tabs.ts";

describe("tabs", () => {
  it("lists Overview, Account, Leaderboard, News, Audit in order", () => {
    expect(tabs.map((tab) => tab.id)).toEqual(["overview", "account", "leaderboard", "news", "audit"]);
    expect(tabs.map((tab) => tab.order)).toEqual([0, 50, 60, 70, 80]);
  });

  it("gives every tab a title, a Tile and a Panel", () => {
    for (const tab of tabs) {
      expect(tab.title.length).toBeGreaterThan(0);
      expect(typeof tab.Tile).toBe("function");
      expect(typeof tab.Panel).toBe("function");
    }
  });
});
