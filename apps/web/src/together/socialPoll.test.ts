// R5659000: the player's own answer to a friend request or daily challenge reaches the toast's listeners as a
// take-back does (`onNotificationGonePush`), and sends nothing. R9144000: so does opening a daily game or a replay.

import { afterEach, describe, expect, it, vi } from "vitest";

import { notificationAnswered, onNotificationGonePush } from "./socialPoll.ts";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("R5659000 an answer in the tab reaches the toast's listeners", () => {
  it("R5659000 notificationAnswered calls every gone listener with its kind and subject, and sends nothing", () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
    const first: [string, string][] = [];
    const second: [string, string][] = [];
    const stopFirst = onNotificationGonePush((kind, subject) => {
      first.push([kind, subject]);
    });
    const stopSecond = onNotificationGonePush((kind, subject) => {
      second.push([kind, subject]);
    });
    try {
      notificationAnswered("friendRequest", "rq-1");
      stopSecond();
      notificationAnswered("dailyChallenge", "dc-1");
      expect(first).toEqual([
        ["friendRequest", "rq-1"],
        ["dailyChallenge", "dc-1"],
      ]);
      expect(second).toEqual([["friendRequest", "rq-1"]]);
      expect(fetchSpy).not.toHaveBeenCalled();
    } finally {
      stopFirst();
      stopSecond();
    }
  });
});

describe("R9144000 an opened game or replay reaches the toast's listeners", () => {
  it("R9144000 notificationAnswered passes the daily and shared replay kinds to every listener and sends nothing", () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
    const heard: [string, string][] = [];
    const stop = onNotificationGonePush((kind, id) => {
      heard.push([kind, id]);
    });
    try {
      for (const kind of ["dailyMove", "dailyEnded", "dailyAnswered", "replayShared"] as const) notificationAnswered(kind, "m-1");
      expect(heard).toEqual([
        ["dailyMove", "m-1"],
        ["dailyEnded", "m-1"],
        ["dailyAnswered", "m-1"],
        ["replayShared", "m-1"],
      ]);
      expect(fetchSpy).not.toHaveBeenCalled();
    } finally {
      stop();
    }
  });
});
