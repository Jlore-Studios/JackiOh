// R765: the queue followed off `/play`, and the live game the menus' banner offers.

import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import {
  DEVICE_KEY_PREFIX,
  LIVE_GAME_POLL_SECONDS,
  MATCH_FOUND_NAV_DELAY_MS,
  QUEUE_ENDED_AFTER_READS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
import {
  resetProficiencySyncForTests,
  useProficiencyAccountSync,
  type ProficiencyAccountApi,
} from "../cards/proficiencySync.ts";
import { __resetWalletForTests } from "../economy/wallet.ts";
import { ApiRequestError, ApiUnreachableError, type MeResponse } from "./api.ts";
import { saysWhatAnAccountKeeps } from "./casualGame.ts";
import { callWithRenewal, type Account } from "./gate.ts";
import { forgetGuest, keepGuest } from "./guest.ts";
import {
  LOBBY_UNREACHABLE_AFTER_READS,
  MATCH_FOUND_STATUS,
  QUEUE_FORMAT_KEY,
  QUEUE_SINCE_KEY,
  QUEUE_STORAGE_KEY,
  bannerGameOf,
  forgetQueued,
  liveGameOf,
  markLeaveTooLate,
  readLeaveMark,
  readQueued,
  readQueuedFormat,
  readQueuedSince,
  rememberQueued,
  settleLeaveMark,
  useLeaveTooLate,
  useLiveGame,
  useQueueFollow,
  useQueueTicketWait,
  useQueueUnreachable,
  useQueued,
  type BannerGame,
  type QueueTicketRead,
} from "./liveGame.ts";
import { writeSession } from "./session.ts";
import { navigate, paths } from "./navigate.ts";
import { fakeWorkers } from "../test/fakeWorker.ts";
import { must, signIn } from "../test/stubServer.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";

vi.mock("./navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});
vi.mock("./gate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./gate.ts")>();
  return { ...actual, callWithRenewal: vi.fn(actual.callWithRenewal) };
});

/** The queue follow's pace (R897000). */
const POLL_MS = SERIES_POLL_SECONDS * 1000;
/** R3207001: the live-game banner's. */
const BANNER_MS = LIVE_GAME_POLL_SECONDS * 1000;

function me(
  currentMatchId: string | null,
  currentSeriesId: string | null = null,
  currentDuosMatchId: string | null = null,
): MeResponse {
  return {
    profile: { id: "p1", status: "active" },
    emailVerified: true,
    currentMatchId,
    currentSeriesId,
    currentDuosMatchId,
    email: "player@example.com",
  };
}

/** Where the banner's game is, if it has a place. */
function pathOf(game: BannerGame | null): string | undefined {
  return game === null || game.kind === "bot" ? undefined : game.path;
}

function ready(answer: MeResponse, token = "tok-1"): Account {
  return { kind: "ready", token, me: answer };
}

async function flush(): Promise<void> {
  await act(async () => {
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

async function advance(ms: number): Promise<void> {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  vi.mocked(navigate).mockReset();
  // R5489000: dedupes by game id per page; a new test is a new page.
  __resetWalletForTests();
  resetProficiencySyncForTests();
});

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
  vi.restoreAllMocks();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("R765 the live game an account read names", () => {
  it("R765 liveGameOf reads the board, the series screen between games, or nothing; the board wins", () => {
    expect(liveGameOf(me("m-1"))).toEqual({ kind: "match", id: "m-1", path: paths.match("m-1") });
    expect(liveGameOf(me(null, "s-1"))).toEqual({ kind: "series", id: "s-1", path: paths.series("s-1") });
    expect(liveGameOf(me("m-1", "s-1"))?.path).toBe(paths.match("m-1"));
    expect(liveGameOf(me(null))).toBeNull();
    expect(liveGameOf({ currentMatchId: "" })).toBeNull();
  });

  it("R1566000 bannerGameOf adds the live co-op game at /duos/<id>; a match or series comes first; liveGameOf leaves it out", () => {
    expect(bannerGameOf(me(null, null, "d-1"))).toEqual({ kind: "duos", id: "d-1", path: paths.duos("d-1") });
    expect(liveGameOf(me(null, null, "d-1"))).toBeNull();
    expect(pathOf(bannerGameOf(me("m-1", null, "d-1")))).toBe(paths.match("m-1"));
    expect(pathOf(bannerGameOf(me(null, "s-1", "d-1")))).toBe(paths.series("s-1"));
    expect(bannerGameOf(me(null, null, ""))).toBeNull();
    expect(bannerGameOf(me(null))).toBeNull();
  });

  it("R765 useLiveGame is the account's game, and none for an account that is not ready", () => {
    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    expect(pathOf(renderHook(() => useLiveGame(ready(me("m-1")), read)).result.current)).toBe("/match/m-1");
    for (const account of [{ kind: "loading" }, { kind: "anonymous" }, { kind: "error", message: "down" }] as Account[]) {
      expect(renderHook(() => useLiveGame(account, read)).result.current).toBeNull();
    }
    expect(renderHook(() => useLiveGame(ready(me(null)), read)).result.current).toBeNull();
  });

  it("R765 a live game is read again every LIVE_GAME_POLL_SECONDS, and is gone once a read says it ended", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    const account = ready(me("m-1"));
    const { result } = renderHook(() => useLiveGame(account, read));
    expect(read).not.toHaveBeenCalled();

    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(read).toHaveBeenCalledWith("tok-1");
    expect(pathOf(result.current)).toBe("/match/m-1");

    read.mockRejectedValueOnce(new Error("network down"));
    await advance(BANNER_MS);
    expect(pathOf(result.current)).toBe("/match/m-1");

    read.mockResolvedValue(me(null));
    await advance(BANNER_MS);
    expect(result.current).toBeNull();

    // No game left: no more reads.
    const reads = read.mock.calls.length;
    await advance(BANNER_MS * 3);
    expect(read).toHaveBeenCalledTimes(reads);
  });

  it("R1566000 useLiveGame offers a live co-op game, read again every LIVE_GAME_POLL_SECONDS, and gone once a read says it ended", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null, null, "d-1"));
    const account = ready(me(null, null, "d-1"));
    const { result } = renderHook(() => useLiveGame(account, read));
    expect(result.current).toEqual({ kind: "duos", id: "d-1", path: "/duos/d-1" });
    expect(read).not.toHaveBeenCalled();

    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(pathOf(result.current)).toBe("/duos/d-1");

    read.mockResolvedValue(me(null));
    await advance(BANNER_MS);
    expect(result.current).toBeNull();
  });

  it("R8982000 a bot's game is read again every LIVE_GAME_POLL_SECONDS and goes once a read says it ended", async () => {
    vi.useFakeTimers();
    const playing: MeResponse = { ...me(null), botGame: { name: "runner" } };
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(playing);
    const account = ready(playing);
    const { result } = renderHook(() => useLiveGame(account, read));
    expect(result.current).toEqual({ kind: "bot", name: "runner" });

    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(result.current).toEqual({ kind: "bot", name: "runner" });

    read.mockResolvedValue(me(null));
    await advance(BANNER_MS);
    expect(result.current).toBeNull();
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("R8982000 the player's own game comes before their bot's", () => {
    const botGame = { name: "runner" };
    expect(bannerGameOf({ ...me("m-1"), botGame })?.kind).toBe("match");
    expect(bannerGameOf({ ...me(null, null, "d-1"), botGame })?.kind).toBe("duos");
    expect(bannerGameOf({ ...me(null), botGame })).toEqual({ kind: "bot", name: "runner" });
    // No pairing: Play, the queue follow and the challenge toast go nowhere for it.
    const answer: MeResponse = { ...me(null), botGame };
    expect(liveGameOf(answer)).toBeNull();
  });

  it("a woken page reads the live game again at once, never overlapping", async () => {
    vi.useFakeTimers();
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    try {
      const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
      const account = ready(me("m-1"));
      const { result } = renderHook(() => useLiveGame(account, read));
      await advance(BANNER_MS);
      expect(read).toHaveBeenCalledTimes(1);

      // A hidden tab reads nothing; a visible one reads once.
      setVisibility("hidden");
      await flush();
      expect(read).toHaveBeenCalledTimes(1);
      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(2);

      // While one read is out, neither kind of wake adds another.
      let answer: (me: MeResponse) => void = () => undefined;
      read.mockReturnValueOnce(
        new Promise<MeResponse>((resolve) => {
          answer = resolve;
        }),
      );
      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(3);
      setVisibility("visible");
      window.dispatchEvent(new Event("online"));
      await flush();
      expect(read).toHaveBeenCalledTimes(3);
      expect(pathOf(result.current)).toBe("/match/m-1");

      // The game ended while the tab slept.
      read.mockResolvedValue(me(null));
      answer(me("m-1"));
      await flush();
      expect(pathOf(result.current)).toBe("/match/m-1");
      window.dispatchEvent(new Event("online"));
      await flush();
      expect(read).toHaveBeenCalledTimes(4);
      expect(result.current).toBeNull();

      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(4);
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("R3205000 the live-game banner's read pauses in a hidden tab, reads once when it shows and goes on at its pace", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    renderHook(() => useLiveGame(ready(me("m-1")), read));
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);

    setVisibility("hidden");
    await advance(3 * BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);

    setVisibility("visible");
    await flush();
    expect(read).toHaveBeenCalledTimes(2);
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(3);
  });

  it("R3207001 the live-game banner reads at LIVE_GAME_POLL_SECONDS, slower than the queue follow", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    renderHook(() => useLiveGame(ready(me("m-1")), read));

    await advance(POLL_MS);
    expect(read).not.toHaveBeenCalled();
    await advance(BANNER_MS - POLL_MS - 1);
    expect(read).not.toHaveBeenCalled();
    await advance(1);
    expect(read).toHaveBeenCalledTimes(1);
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  // #3899 (state 5, B4): a newer account read wins over an older poll's.
  it("R765 a fresh account read wins over the last poll's answer", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    const { result, rerender } = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me("m-1")) },
    });
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(result.current, "the poll said the game ended").toBeNull();

    rerender({ account: ready(me("m-2")) });
    expect(pathOf(result.current)).toBe("/match/m-2");
  });

  it("R765 an account with no live game is not polled", async () => {
    vi.useFakeTimers();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    renderHook(() => useLiveGame(ready(me(null)), read));
    await advance(BANNER_MS * 3);
    expect(read).not.toHaveBeenCalled();
  });
});

describe("R765 the queue this tab joined", () => {
  it("R765 is remembered per tab, by mode, and forgotten", () => {
    expect(readQueued()).toBeNull();
    rememberQueued("bo3");
    expect(readQueued()).toBe("bo3");
    expect(window.sessionStorage.getItem(QUEUE_STORAGE_KEY)).toBe("bo3");
    expect(window.localStorage.getItem(QUEUE_STORAGE_KEY), "never shared with other tabs").toBeNull();
    forgetQueued();
    expect(readQueued()).toBeNull();
  });

  it("R3729001 the moment the queue began is written with the mode, read back and cleared with it", () => {
    expect(readQueuedSince()).toBeNull();
    rememberQueued("bo1", 1_700_000_000_000);
    expect(readQueuedSince()).toBe(1_700_000_000_000);
    expect(window.sessionStorage.getItem(QUEUE_SINCE_KEY)).toBe("1700000000000");
    expect(window.localStorage.getItem(QUEUE_SINCE_KEY), "never shared with other tabs").toBeNull();
    // One argument still queues, from now.
    vi.useFakeTimers();
    vi.setSystemTime(1_800_000_000_000);
    rememberQueued("random");
    expect(readQueuedSince()).toBe(1_800_000_000_000);
    forgetQueued();
    expect(readQueuedSince()).toBeNull();
    expect(window.sessionStorage.getItem(QUEUE_SINCE_KEY)).toBeNull();
    expect(readQueued()).toBeNull();
  });

  // docs/implicit-states.md L18 and Not states: the Format pick is kept and cleared with the mode; a queue kept
  // before #6699, or a pick that is not one, reads "all".
  it("R6371000 the format a tab queued in is written with the mode and cleared with it; none kept reads all", () => {
    rememberQueued("random", 1_700_000_000_000, "random");
    expect(readQueuedFormat()).toBe("random");
    expect(window.sessionStorage.getItem(QUEUE_FORMAT_KEY)).toBe("random");
    expect(window.localStorage.getItem(QUEUE_FORMAT_KEY), "never shared with other tabs").toBeNull();
    forgetQueued();
    expect(window.sessionStorage.getItem(QUEUE_FORMAT_KEY)).toBeNull();
    expect(readQueuedFormat()).toBe("all");

    // A queue kept before the pick: the mode and the moment, no format.
    window.sessionStorage.setItem(QUEUE_STORAGE_KEY, "random");
    window.sessionStorage.setItem(QUEUE_SINCE_KEY, "42");
    expect(readQueued()).toBe("random");
    expect(readQueuedFormat()).toBe("all");
    window.sessionStorage.setItem(QUEUE_FORMAT_KEY, "no-such-format");
    expect(readQueuedFormat()).toBe("all");
  });

  it("R3729001 a missing or malformed moment reads as none", () => {
    for (const bad of ["", "soon", "-5", "12.5", "1e9", "99999999999999999999"]) {
      window.sessionStorage.setItem(QUEUE_SINCE_KEY, bad);
      expect(readQueuedSince(), JSON.stringify(bad)).toBeNull();
    }
    window.sessionStorage.setItem(QUEUE_SINCE_KEY, "42");
    expect(readQueuedSince()).toBe(42);
  });

  it("R765 anything else in storage is no queue, and storage that throws costs nothing", () => {
    window.sessionStorage.setItem(QUEUE_STORAGE_KEY, "ranked");
    expect(readQueued()).toBeNull();
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(() => {
      rememberQueued("bo1");
    }).not.toThrow();
    expect(readQueued()).toBeNull();
  });

  it("R765 useQueued follows every change this tab makes", () => {
    const { result } = renderHook(() => useQueued());
    expect(result.current).toBeNull();
    act(() => {
      rememberQueued("random");
    });
    expect(result.current).toBe("random");
    act(() => {
      forgetQueued();
    });
    expect(result.current).toBeNull();
  });
});

describe("R9565000 the pressed-Leave mark", () => {
  it("R9565000 the pressed-Leave mark is cleared by a new queue, by forgetting it, and by a read begun after it that names a ticket", () => {
    const { result } = renderHook(() => useLeaveTooLate());
    const marked = (): void => {
      act(() => {
        rememberQueued("bo1");
        markLeaveTooLate();
      });
      expect(result.current).toBe(true);
    };

    marked();
    act(() => {
      rememberQueued("bo1");
    });
    expect(result.current).toBe(false);

    marked();
    act(() => {
      forgetQueued();
    });
    expect(result.current).toBe(false);

    act(() => {
      rememberQueued("bo1");
    });
    // A read already out when the mark was set carries the older answer and clears nothing.
    const before = readLeaveMark();
    act(() => {
      markLeaveTooLate();
      settleLeaveMark(before, true);
    });
    expect(result.current).toBe(true);
    const after = readLeaveMark();
    act(() => {
      settleLeaveMark(after, false);
      settleLeaveMark(after, undefined);
    });
    expect(result.current).toBe(true);
    act(() => {
      settleLeaveMark(after, true);
    });
    expect(result.current).toBe(false);
    act(() => {
      forgetQueued();
    });
  });
});

describe("R765 a pairing takes the player to the game from any screen", () => {
  function Follower({ path, read }: { path: string; read: (token: string) => Promise<MeResponse> }) {
    const found = useQueueFollow(path, read);
    return found === null ? null : <p data-testid="found">{MATCH_FOUND_STATUS}</p>;
  }

  function FollowedProbe({ path, read }: { path: string; read: (token: string) => Promise<MeResponse> }) {
    const found = useQueueFollow(path, read);
    const unreachable = useQueueUnreachable();
    return (
      <>
        {found === null ? null : <p data-testid="found">{MATCH_FOUND_STATUS}</p>}
        <p data-testid="unreachable">{unreachable ? "down" : "up"}</p>
      </>
    );
  }

  it("R765 a tab that is not queued reads nothing", async () => {
    vi.useFakeTimers();
    signIn();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    render(<Follower path={paths.decks} read={read} />);
    await advance(POLL_MS * 3);
    expect(read).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
  });

  it("R1566000 a co-op game is no pairing: the queue follow neither announces it nor goes there", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null, null, "d-1"));
    render(<Follower path={paths.decks} read={read} />);

    await flush();
    await advance(POLL_MS);
    expect(read).toHaveBeenCalled();
    await advance(MATCH_FOUND_NAV_DELAY_MS);
    expect(screen.queryByTestId("found")).toBeNull();
    expect(navigate).not.toHaveBeenCalled();
    expect(readQueued()).toBe("bo1");
  });

  it("R765 on /play the lobby watches for itself, so the follower reads nothing there", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    render(<Follower path={paths.play} read={read} />);
    await advance(POLL_MS * 3);
    expect(read).not.toHaveBeenCalled();
    expect(readQueued()).toBe("bo1");
  });

  it("R765 elsewhere it reads the account every SERIES_POLL_SECONDS, announces the pairing, then takes the player there", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    render(<Follower path={paths.practice} read={read} />);

    await flush();
    expect(read).toHaveBeenCalledTimes(1);
    expect(read).toHaveBeenCalledWith("e2e-token");
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId("found")).toBeNull();

    read.mockResolvedValue(me("m-9"));
    await advance(POLL_MS);
    expect(screen.getByTestId("found")).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(readQueued(), "paired: out of the queue").toBeNull();
    expect(navigate).not.toHaveBeenCalled();

    await advance(MATCH_FOUND_NAV_DELAY_MS);
    expect(navigate).toHaveBeenCalledWith("/match/m-9");
    expect(screen.queryByTestId("found")).toBeNull();
    const reads = read.mock.calls.length;
    await advance(POLL_MS * 3);
    expect(read).toHaveBeenCalledTimes(reads);
  });

  it("R10420005 a guest's Casual search is followed with their key, and its game counted on the device", async () => {
    vi.useFakeTimers();
    const key = `${DEVICE_KEY_PREFIX}first`;
    keepGuest(key);
    rememberQueued("random");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-9"));
    render(<Follower path={paths.practice} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledWith(key);
    expect(saysWhatAnAccountKeeps("m-9")).toBe(true);
    await advance(MATCH_FOUND_NAV_DELAY_MS);
    expect(navigate).toHaveBeenCalledWith("/match/m-9");
    forgetGuest();
  });

  // Unspecified: R10420000 drops the guest at a sign-in, and names no search it had under way.
  it("a sign-in during a guest's search has the follow read the account, whose reads end the wait", async () => {
    vi.useFakeTimers();
    const key = `${DEVICE_KEY_PREFIX}first`;
    keepGuest(key);
    rememberQueued("random");
    const read = vi
      .fn<(token: string) => Promise<MeResponse>>()
      .mockImplementation((token) => Promise.resolve({ ...me(null), queued: token === key }));
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBe("random");

    writeSession({ accessToken: "tok-1" });
    for (let round = 0; round < QUEUE_ENDED_AFTER_READS; round += 1) {
      expect(readQueued()).toBe("random");
      await advance(POLL_MS);
    }
    expect(read.mock.calls.map(([token]) => token)).toEqual([key, ...Array<string>(QUEUE_ENDED_AFTER_READS).fill("tok-1")]);
    expect(readQueued()).toBeNull();
    expect(navigate).not.toHaveBeenCalled();
  });

  it("a woken page reads the queue follow again at once, then follows the pairing", async () => {
    vi.useFakeTimers();
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    try {
      signIn();
      rememberQueued("bo1");
      const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
      render(<Follower path={paths.decks} read={read} />);
      await flush();
      expect(read).toHaveBeenCalledTimes(1);

      setVisibility("hidden");
      await flush();
      expect(read).toHaveBeenCalledTimes(1);
      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(2);

      // While one read is out, a second wake adds none.
      let answer: (me: MeResponse) => void = () => undefined;
      read.mockReturnValueOnce(
        new Promise<MeResponse>((resolve) => {
          answer = resolve;
        }),
      );
      window.dispatchEvent(new Event("online"));
      await flush();
      expect(read).toHaveBeenCalledTimes(3);
      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(3);
      answer(me(null));
      await flush();

      // Paired while the tab slept.
      read.mockResolvedValue(me("m-9"));
      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(4);
      expect(screen.getByTestId("found")).toHaveTextContent(MATCH_FOUND_STATUS);
      expect(readQueued(), "paired: out of the queue").toBeNull();
      await advance(MATCH_FOUND_NAV_DELAY_MS);
      expect(navigate).toHaveBeenCalledWith("/match/m-9");

      setVisibility("visible");
      await flush();
      expect(read).toHaveBeenCalledTimes(4);
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("R3205000 the queue follow keeps reading in a hidden tab, for its reads keep the ticket alive (R897000)", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledTimes(1);

    setVisibility("hidden");
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(3);
  });

  it("R8986000 the queue wait reads on the worker's ticks while the page's timers are held", async () => {
    // The page's interval is faked and never advanced: a long-hidden tab's, as good as stopped.
    vi.useFakeTimers();
    const made = fakeWorkers();
    try {
      signIn();
      rememberQueued("bo1");
      const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
      render(<Follower path={paths.decks} read={read} />);
      await flush();
      expect(read).toHaveBeenCalledTimes(1);
      const worker = must(made[0], "the wait's worker");
      expect([...worker.waits().values()]).toEqual([POLL_MS]);

      setVisibility("hidden");
      for (let reads = 2; reads <= 4; reads += 1) {
        worker.tick();
        await flush();
        expect(read).toHaveBeenCalledTimes(reads);
      }

      cleanup();
      expect(worker.terminated, "no wait, no worker").toBe(true);
      expect(made).toHaveLength(1);
    } finally {
      cleanup();
      vi.unstubAllGlobals();
    }
  });

  it("R3207001 the queue follow keeps SERIES_POLL_SECONDS", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    render(<Follower path={paths.practice} read={read} />);

    await flush();
    expect(read).toHaveBeenCalledTimes(1);
    for (let round = 2; round <= 4; round += 1) {
      await advance(POLL_MS);
      expect(read).toHaveBeenCalledTimes(round);
    }
  });

  it("R765 a Conquest pairing goes to the series screen", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo3");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null, "s-4"));
    render(<Follower path={paths.landing} read={read} />);
    await flush();
    await advance(MATCH_FOUND_NAV_DELAY_MS);
    expect(navigate).toHaveBeenCalledWith("/series/s-4");
  });

  it("R897000 a queue the server no longer names twice in a row is forgotten, and the follower stops", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue({ ...me(null), queued: false });
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledTimes(1);
    expect(readQueued(), "one ended read is not enough").toBe("bo1");

    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    expect(readQueued(), "two ended reads in a row end the follow").toBeNull();
    expect(navigate).not.toHaveBeenCalled();
    const reads = read.mock.calls.length;
    await advance(POLL_MS * 3);
    expect(read).toHaveBeenCalledTimes(reads);
  });

  it("R897000 one false read, or none at all, keeps the wait", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("random");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue({ ...me(null), queued: false });
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBe("random");

    read.mockResolvedValue({ ...me(null), queued: true });
    await advance(POLL_MS);
    expect(readQueued()).toBe("random");
    read.mockResolvedValue({ ...me(null), queued: false });
    await advance(POLL_MS);
    expect(readQueued(), "ended reads on either side of a live one never meet").toBe("random");
    cleanup();

    // A server that never names the queue (older than R897000) never ends it either.
    rememberQueued("random");
    const silent = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    render(<Follower path={paths.decks} read={silent} />);
    await flush();
    await advance(POLL_MS * 3);
    expect(silent).toHaveBeenCalled();
    expect(readQueued()).toBe("random");
  });

describe("R5489000 the menus announce a game that paid", () => {
  /** `announceGamePaid`'s wallet events, counted. */
  function watchWallet(): () => number {
    let count = 0;
    const onChanged = (): void => {
      count += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    onTestFinished(() => {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    });
    return () => count;
  }

  /** The proficiency sync, loading through `load`. */
  function syncProficiency(load: () => Promise<{ cards: never[] }>): void {
    const api: ProficiencyAccountApi = { load, put: vi.fn(() => Promise.resolve({ cards: [] })) };
    const account: Account = {
      kind: "ready",
      token: "tok-1",
      me: me(null),
    };
    renderHook(() => {
      useProficiencyAccountSync(account, api);
    });
  }

  it("R5489000 a match that leaves the account read announces the wallet and the proficiency once", async () => {
    const announced = watchWallet();
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    syncProficiency(load);
    await flush();
    expect(load).toHaveBeenCalledTimes(1);

    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    const { rerender } = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me("m-1")) },
    });
    expect(announced()).toBe(0);

    rerender({ account: ready(me(null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);

    rerender({ account: ready(me(null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);
    expect(read).not.toHaveBeenCalled();
  });

  it("R8982000 each bot game that ends announces the wallet, a second one by the same bot included", async () => {
    const announced = watchWallet();
    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    const playing = (): MeResponse => ({ ...me(null), botGame: { name: "runner" } });
    const { rerender } = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(playing()) },
    });
    rerender({ account: ready(playing()) });
    expect(announced()).toBe(0);
    rerender({ account: ready(me(null)) });
    expect(announced()).toBe(1);
    rerender({ account: ready(playing()) });
    expect(announced()).toBe(1);
    rerender({ account: ready(me(null)) });
    expect(announced()).toBe(2);
    rerender({ account: ready(playing()) });
    rerender({ account: ready(me(null), "tok-2") });
    await flush();
    expect(announced()).toBe(2);
  });

  it("R5489000 a match giving way to its series screen announces once; a series giving way to none announces nothing", async () => {
    const announced = watchWallet();
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    syncProficiency(load);
    await flush();

    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    const { rerender } = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me("m-1", "s-1")) },
    });
    expect(announced()).toBe(0);

    // Between Conquest games the account names the series: the match paid.
    rerender({ account: ready(me(null, "s-1")) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);

    rerender({ account: ready(me(null, "s-1")) });
    await flush();
    rerender({ account: ready(me(null, null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("R5489000 a co-op game that leaves announces; a sign-out or account change announces nothing", async () => {
    const announced = watchWallet();
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    syncProficiency(load);
    await flush();

    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    const { rerender } = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me(null, null, "d-1")) },
    });
    rerender({ account: ready(me(null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);

    rerender({ account: { kind: "anonymous" } });
    await flush();
    expect(announced()).toBe(1);

    // Another account signing in forgets it too, and its own game is a first sighting.
    rerender({ account: ready(me("m-9"), "tok-2") });
    await flush();
    expect(announced()).toBe(1);
    rerender({ account: ready(me("m-9"), "tok-2") });
    await flush();
    expect(announced()).toBe(1);
  });

  it("R5489000 two mounted menus announce one game once", async () => {
    const announced = watchWallet();
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    syncProficiency(load);
    await flush();

    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    const first = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me("m-1")) },
    });
    const second = renderHook(({ account }: { account: Account }) => useLiveGame(account, read), {
      initialProps: { account: ready(me("m-1")) },
    });
    expect(announced()).toBe(0);

    first.rerender({ account: ready(me(null)) });
    second.rerender({ account: ready(me(null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("R5489000 the hook's own poll catches a game the next account read still named", async () => {
    vi.useFakeTimers();
    const announced = watchWallet();
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    syncProficiency(load);
    await flush();
    expect(load).toHaveBeenCalledTimes(1);

    // After Abandon the pay write has not committed yet.
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    const account = ready(me("m-1"));
    const { result } = renderHook(() => useLiveGame(account, read));
    expect(announced()).toBe(0);

    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(read).toHaveBeenCalledWith("tok-1");
    expect(result.current).toBeNull();
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);
  });
});

  // #3899 (state 5, L10): the count of gone reads belongs to one wait.
  it("R897000 a new wait counts its own reads: a gone read the last wait left never ends it early", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue({ ...me(null), queued: false });
    const { rerender } = render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledTimes(1);
    expect(readQueued()).toBe("bo1");

    // On /play, which watches for itself, the person leaves the queue and joins it again.
    rerender(<Follower path={paths.play} read={read} />);
    act(() => {
      forgetQueued();
      rememberQueued("bo1");
    });
    rerender(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledTimes(2);
    expect(readQueued(), "the new wait's first gone read is its first").toBe("bo1");

    await advance(POLL_MS);
    expect(readQueued(), "its second in a row ends it").toBeNull();
  });

  // #3899 (state 5, L11): a read that never came back neither counts nor breaks the row.
  it("R897000 a failed read between two gone reads does not break the row", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue({ ...me(null), queued: false });
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBe("bo1");

    read.mockRejectedValueOnce(new Error("network down"));
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    expect(readQueued(), "a failed read keeps the wait").toBe("bo1");

    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(3);
    expect(readQueued()).toBeNull();
  });

  // #3899 (state 5, L12): a renewal that finds the account signed out ends the wait, as no session does.
  it("R765 a read answered signed out forgets the queue", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-1"));
    vi.mocked(callWithRenewal).mockResolvedValueOnce({ kind: "signedOut", expired: true });
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBeNull();

    await advance(POLL_MS * 3);
    expect(read).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
  });

  it("R765 a read that fails is ignored and retried; a tab with no session forgets the queue", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("random");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockRejectedValue(new Error("network down"));
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    expect(readQueued()).toBe("random");
    expect(navigate).not.toHaveBeenCalled();
    cleanup();

    window.localStorage.clear();
    render(<Follower path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBeNull();
  });

  it("R3792000 the follow counts unreachable reads in a row and one answered read clears them", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const down = new ApiUnreachableError(new TypeError("Failed to fetch"));
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockRejectedValue(down);
    render(<FollowedProbe path={paths.decks} read={read} />);
    await flush();
    expect(read).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    for (let round = 2; round < LOBBY_UNREACHABLE_AFTER_READS; round += 1) {
      await advance(POLL_MS);
      expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    }
    await advance(POLL_MS);
    // The same ticks, only counted: one read per SERIES_POLL_SECONDS.
    expect(read).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");

    // One answered read clears the notice...
    read.mockResolvedValue(me(null));
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    // ...and then a full run is needed again.
    read.mockRejectedValue(down);
    for (let round = 1; round < LOBBY_UNREACHABLE_AFTER_READS; round += 1) {
      await advance(POLL_MS);
      expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    }
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");
  });

  it("R3792000 a 4xx answer clears the follow's count, and a 5xx adds to it", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const down = new ApiRequestError(503, { code: "unavailable", message: "Try again." });
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockRejectedValue(down);
    render(<FollowedProbe path={paths.decks} read={read} />);
    await flush();
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    // A refused read proves the server was reached: the count starts again.
    read.mockRejectedValueOnce(new ApiRequestError(403, { code: "forbidden", message: "No." }));
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    read.mockRejectedValue(down);
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");
  });

  it("R3792000 the follow's notice ends with its wait", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const down = new ApiUnreachableError(new TypeError("Failed to fetch"));
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockRejectedValue(down);
    const view = render(<FollowedProbe path={paths.decks} read={read} />);
    await flush();
    for (let i = 1; i < LOBBY_UNREACHABLE_AFTER_READS; i += 1) await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");

    // On /play the lobby watches for itself: the follow stops and the notice goes with it.
    view.rerender(<FollowedProbe path={paths.play} read={read} />);
    await flush();
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    const reads = read.mock.calls.length;
    await advance(POLL_MS);
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(reads);

    // Back off /play the count starts from nothing.
    view.rerender(<FollowedProbe path={paths.decks} read={read} />);
    await flush();
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    for (let i = 1; i < LOBBY_UNREACHABLE_AFTER_READS; i += 1) await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");

    // Forgetting the queue clears it, and remembering starts a new wait without it.
    act(() => {
      forgetQueued();
    });
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    act(() => {
      rememberQueued("bo1");
    });
    await flush();
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    // A read still out when the wait stops, then failing, marks nothing.
    let rejectOut!: (cause: unknown) => void;
    read.mockReturnValueOnce(
      new Promise<MeResponse>((_resolve, reject) => {
        rejectOut = reject;
      }),
    );
    await advance(POLL_MS);
    act(() => {
      forgetQueued();
    });
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    rejectOut(down);
    await flush();
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    act(() => {
      rememberQueued("bo1");
    });
    await flush();
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    for (let round = 1; round < LOBBY_UNREACHABLE_AFTER_READS - 1; round += 1) {
      await advance(POLL_MS);
      expect(screen.getByTestId("unreachable")).toHaveTextContent("up");
    }
    await advance(POLL_MS);
    expect(screen.getByTestId("unreachable")).toHaveTextContent("down");
  });

  it("R3792000 failed reads between two gone reads still end the wait", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue({ ...me(null), queued: false });
    render(<FollowedProbe path={paths.decks} read={read} />);
    await flush();
    expect(readQueued()).toBe("bo1");
    expect(screen.getByTestId("unreachable")).toHaveTextContent("up");

    read.mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(2);
    expect(readQueued(), "a failed read keeps the wait").toBe("bo1");
    expect(screen.getByTestId("unreachable"), "one failed read shows nothing").toHaveTextContent("up");

    await advance(POLL_MS);
    expect(read).toHaveBeenCalledTimes(3);
    expect(readQueued()).toBeNull();
  });
});

describe("R897000 the shared ticket wait both queue screens use", () => {
  it("R897000 the shared ticket wait ends after QUEUE_ENDED_AFTER_READS consecutive false reads and resets on any other answer", async () => {
    vi.useFakeTimers();
    // How the callers classify one account read: explicit `false` is gone; `true`, absent (an
    // older server) and a pairing are live; a failed read says nothing.
    const classify = (queued: boolean | undefined): QueueTicketRead => (queued === false ? "gone" : "live");
    let next: () => Promise<QueueTicketRead> = () => Promise.resolve(classify(false));
    const tick = vi.fn<() => Promise<QueueTicketRead>>(() => next());
    const onEnded = vi.fn();
    const { rerender } = renderHook(
      ({ active }: { active: boolean }) => useQueueTicketWait(active, (isCurrent) => {
        expect(isCurrent()).toBe(true);
        return tick();
      }, onEnded),
      { initialProps: { active: true } },
    );

    // One gone read is not enough: the mount reads at once, and the Nth consecutive gone read ends it.
    await flush();
    expect(tick).toHaveBeenCalledTimes(1);
    expect(onEnded).not.toHaveBeenCalled();
    for (let i = 2; i < QUEUE_ENDED_AFTER_READS; i += 1) {
      await advance(POLL_MS);
      expect(onEnded).not.toHaveBeenCalled();
    }
    await advance(POLL_MS);
    expect(tick).toHaveBeenCalledTimes(QUEUE_ENDED_AFTER_READS);
    expect(onEnded).toHaveBeenCalledTimes(1);

    // Fired once per wait: further gone reads end nothing more.
    await advance(2 * POLL_MS);
    expect(onEnded).toHaveBeenCalledTimes(1);

    // A wait already over ends nothing: a late gone read after the stop is ignored.
    let answer: (read: QueueTicketRead) => void = () => undefined;
    next = () =>
      new Promise<QueueTicketRead>((resolve) => {
        answer = resolve;
      });
    await advance(POLL_MS);
    rerender({ active: false });
    answer(classify(false));
    await flush();
    expect(onEnded).toHaveBeenCalledTimes(1);

    // A new wait counts from zero: the last wait's gone reads never end it early.
    next = () => Promise.resolve(classify(false));
    rerender({ active: true });
    await flush();
    expect(onEnded).toHaveBeenCalledTimes(1);

    // Falses on either side of a live read never meet: `true` starts the row over.
    next = () => Promise.resolve(classify(true));
    await advance(POLL_MS);
    next = () => Promise.resolve(classify(false));
    await advance(POLL_MS);
    expect(onEnded).toHaveBeenCalledTimes(1);

    // An older server's silence and a failed read keep the wait the same way.
    next = () => Promise.resolve(classify(undefined));
    await advance(POLL_MS);
    next = () => Promise.resolve("ignore");
    await advance(POLL_MS);
    next = () => Promise.resolve(classify(false));
    await advance(POLL_MS);
    expect(onEnded).toHaveBeenCalledTimes(1);

    // Gone reads meeting again end the new wait too.
    await advance(POLL_MS);
    expect(onEnded).toHaveBeenCalledTimes(2);

    // Hidden-tab ticks keep reading: the ticket stays alive (R897000, R3205000).
    const reads = tick.mock.calls.length;
    setVisibility("hidden");
    await advance(POLL_MS);
    expect(tick).toHaveBeenCalledTimes(reads + 1);
  });
});
