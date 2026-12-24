// #8852: the read a daily board's gate began is the board's first, once; any doubt about it and the board reads for itself.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { signIn } from "../test/stubServer.ts";
import { DAILY_REREAD_MS } from "./config.ts";

const getDailyGame = vi.hoisted(() => vi.fn<(matchId: string) => Promise<unknown>>());
vi.mock("../net/daily.ts", () => ({ getDailyGame }));

const { dropFirstRead, firstRead, startFirstRead } = await import("./firstRead.ts");

beforeEach(() => {
  let reads = 0;
  getDailyGame.mockImplementation((matchId) => Promise.resolve(`${matchId} read ${String((reads += 1))}`));
  signIn("tok-first-read");
});

afterEach(() => {
  dropFirstRead();
  vi.useRealTimers();
  getDailyGame.mockReset();
  window.localStorage.clear();
});

describe("#8852 a daily board's first read", () => {
  it("is the one its gate began, handed over once", async () => {
    startFirstRead("/daily/g-1");
    expect(getDailyGame).toHaveBeenCalledTimes(1);
    await expect(firstRead("g-1")).resolves.toBe("g-1 read 1");
    expect(getDailyGame).toHaveBeenCalledTimes(1);
    await expect(firstRead("g-1")).resolves.toBe("g-1 read 2");
  });

  it("starts nothing on another page or without a session", () => {
    startFirstRead("/daily");
    startFirstRead("/practice");
    window.localStorage.clear();
    startFirstRead("/daily/g-1");
    expect(getDailyGame).not.toHaveBeenCalled();
  });

  it("is the board's own for another game, another session, an old read or a failed one", async () => {
    startFirstRead("/daily/g-1");
    await expect(firstRead("g-2")).resolves.toBe("g-2 read 2");

    startFirstRead("/daily/g-1");
    signIn("tok-another");
    await expect(firstRead("g-1")).resolves.toBe("g-1 read 4");

    vi.useFakeTimers();
    startFirstRead("/daily/g-1");
    vi.setSystemTime(Date.now() + DAILY_REREAD_MS + 1);
    await expect(firstRead("g-1")).resolves.toBe("g-1 read 6");

    getDailyGame.mockRejectedValueOnce(new Error("refused"));
    startFirstRead("/daily/g-1");
    await expect(firstRead("g-1")).resolves.toBe("g-1 read 7");
  });
});
