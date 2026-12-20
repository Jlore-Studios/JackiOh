import { describe, expect, it } from "vitest";

import { tabs } from "./tabs.ts";

describe("tabs", () => {
  it("lists Overview, Live, Statistics, Account, Leaderboard, Players, Moderation, News, Audit, Traffic, Pipeline in order", () => {
    expect(tabs.map((tab) => tab.id)).toEqual([
      "overview",
      "live",
      "stats",
      "account",
      "leaderboard",
      "players",
      "moderation",
      "news",
      "audit",
      "traffic",
      "pipeline",
    ]);
    expect(tabs.map((tab) => tab.order)).toEqual([0, 10, 20, 50, 60, 65, 67, 70, 80, 90, 100]);
  });

  it("gives every tab a title, a Tile and a Panel", () => {
    for (const tab of tabs) {
      expect(tab.title.length).toBeGreaterThan(0);
      expect(typeof tab.Tile).toBe("function");
      expect(typeof tab.Panel).toBe("function");
    }
  });
});
