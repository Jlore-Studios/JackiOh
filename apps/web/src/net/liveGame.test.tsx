// R765: the player's online game, followed from anywhere in the client (`liveGame.ts`): the queue
// this tab joined, followed off `/play`, and the live game the menus' banner offers the way back to.

import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { LIVE_GAME_POLL_SECONDS, MATCH_FOUND_NAV_DELAY_MS, SERIES_POLL_SECONDS } from "@jackioh/server-config";
import {
  resetProficiencySyncForTests,
  useProficiencyAccountSync,
  type ProficiencyAccountApi,
} from "../cards/proficiencySync.ts";
import { __resetWalletForTests } from "../economy/wallet.ts";
import type { MeResponse } from "./api.ts";
import { callWithRenewal, type Account } from "./gate.ts";
import {
  MATCH_FOUND_STATUS,
  QUEUE_SINCE_KEY,
  QUEUE_STORAGE_KEY,
  bannerGameOf,
  forgetQueued,
  liveGameOf,
  readQueued,
  readQueuedSince,
  rememberQueued,
  useLiveGame,
  useQueueFollow,
  useQueued,
} from "./liveGame.ts";
import { navigate, paths } from "./navigate.ts";
import { signIn } from "../test/stubServer.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";

vi.mock("./navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});
// The real renewal, which a test may have answer once as signed out.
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
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId,
    currentSeriesId,
    currentDuosMatchId,
    email: "player@example.com",
  };
}

function ready(answer: MeResponse, token = "tok-1"): Account {
  return { kind: "ready", token, me: answer };
}

/** Let resolved promises run, inside `act`. */
async function flush(): Promise<void> {
  await act(async () => {
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

/** Move the fake clock on, then let what it set off settle. */
async function advance(ms: number): Promise<void> {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  vi.mocked(navigate).mockReset();
  // R5489000: the paid-game announcement dedupes by game id for the page's lifetime; a new test is a new page.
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
    expect(bannerGameOf(me("m-1", null, "d-1"))?.path).toBe(paths.match("m-1"));
    expect(bannerGameOf(me(null, "s-1", "d-1"))?.path).toBe(paths.series("s-1"));
    expect(bannerGameOf(me(null, null, ""))).toBeNull();
    expect(bannerGameOf(me(null))).toBeNull();
  });

  it("R765 useLiveGame is the account's game, and none for an account that is not ready", () => {
    const read = vi.fn<(token: string) => Promise<MeResponse>>();
    expect(renderHook(() => useLiveGame(ready(me("m-1")), read)).result.current?.path).toBe("/match/m-1");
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
    expect(result.current?.path).toBe("/match/m-1");

    read.mockRejectedValueOnce(new Error("network down"));
    await advance(BANNER_MS);
    expect(result.current?.path).toBe("/match/m-1");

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
    expect(result.current?.path).toBe("/duos/d-1");

    read.mockResolvedValue(me(null));
    await advance(BANNER_MS);
    expect(result.current).toBeNull();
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
      expect(result.current?.path).toBe("/match/m-1");

      // The game ended while the tab slept.
      read.mockResolvedValue(me(null));
      answer(me("m-1"));
      await flush();
      expect(result.current?.path).toBe("/match/m-1");
      window.dispatchEvent(new Event("online"));
      await flush();
      expect(read).toHaveBeenCalledTimes(4);
      expect(result.current).toBeNull();

      // With no game left it no longer listens.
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

    // Not at the queue follow's pace, nor a tick before its own.
    await advance(POLL_MS);
    expect(read).not.toHaveBeenCalled();
    await advance(BANNER_MS - POLL_MS - 1);
    expect(read).not.toHaveBeenCalled();
    await advance(1);
    expect(read).toHaveBeenCalledTimes(1);
    await advance(BANNER_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  // #3899 (`docs/implicit-states.md`, state 5, B4): the poll's answer belongs to the account read it
  // followed, so a newer account read is shown, never the older poll's.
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
    expect(result.current?.path).toBe("/match/m-2");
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

describe("R765 a pairing takes the player to the game from any screen", () => {
  function Follower({ path, read }: { path: string; read: (token: string) => Promise<MeResponse> }) {
    const found = useQueueFollow(path, read);
    return found === null ? null : <p data-testid="found">{MATCH_FOUND_STATUS}</p>;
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

      // Out of the queue it listens no more.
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

    // A live read between two ended ones resets the count.
    read.mockResolvedValue({ ...me(null), queued: true });
    await advance(POLL_MS);
    expect(readQueued()).toBe("random");
    read.mockResolvedValue({ ...me(null), queued: false });
    await advance(POLL_MS);
    expect(readQueued(), "ended reads on either side of a live one never meet").toBe("random");
    cleanup();

    // A server that never names the queue (older than R897000) never ends it either.
    // A server that never names the queue never ends it either.
    rememberQueued("random");
    const silent = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me(null));
    render(<Follower path={paths.decks} read={silent} />);
    await flush();
    await advance(POLL_MS * 3);
    expect(silent).toHaveBeenCalled();
    expect(readQueued()).toBe("random");
  });

describe("R5489000 the menus announce a game that paid", () => {
  /** `announceGamePaid`'s wallet event, counted: the pill reads the wallet again for each. */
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

  /** The shared proficiency sync, as every gated screen mounts it, loading through `load`. */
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

    // A further match-less read announces nothing more.
    rerender({ account: ready(me(null)) });
    await flush();
    expect(announced()).toBe(1);
    expect(load).toHaveBeenCalledTimes(2);
    expect(read).not.toHaveBeenCalled();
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

    // The series screen lingering announces nothing more, and the forfeited-nothing series leaving neither.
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

    // Signing out forgets the game without announcing.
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

    // The account read after Abandon still names the match: the pay write has not committed yet.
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

  // #3899 (`docs/implicit-states.md`, state 5, L10): the count of gone reads belongs to one wait.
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

  // #3899 (state 5, L11): as `/play`'s watch, a read that never came back neither counts nor breaks the row.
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
});
