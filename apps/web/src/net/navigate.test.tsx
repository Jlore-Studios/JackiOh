// R1754000: a page that holds work a move would lose registers a leave guard (`guardLeaving`), and
// `navigate`, the browser's Back and Forward and the queue's move to a pairing all wait for it.
// A separate file from `liveGame.test.tsx`, which mocks `navigate`.

import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import { useLayoutEffect, type ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MATCH_FOUND_NAV_DELAY_MS, SERIES_POLL_SECONDS } from "@jackioh/server-config";
import type { MeResponse } from "./api.ts";
import { MATCH_FOUND_STATUS, readQueued, rememberQueued, useQueueFollow } from "./liveGame.ts";
import { guardLeaving, leaveFirst, navigate, paths, useLeaveGuard, usePathname } from "./navigate.ts";
import { at, signIn } from "../test/stubServer.ts";
import { traverse } from "../test/flush.ts";

function me(currentMatchId: string | null): MeResponse {
  return {
    profile: { id: "p1", status: "active" },
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId,
    currentSeriesId: null,
    currentDuosMatchId: null,
    email: "player@example.com",
  };
}

/** Move the fake clock on, then let what it set off settle. */
async function advance(ms: number): Promise<void> {
  await act(async () => {
    vi.advanceTimersByTime(ms);
    for (let i = 0; i < 10; i += 1) await Promise.resolve();
  });
}

function Follower({ path, read }: { path: string; read: (token: string) => Promise<MeResponse> }) {
  const found = useQueueFollow(path, read);
  return found === null ? null : <p data-testid="found">{MATCH_FOUND_STATUS}</p>;
}

const releases: (() => void)[] = [];

/** Registers a guard that keeps the moves it is handed. */
function guard(): (() => void)[] {
  const held: (() => void)[] = [];
  releases.push(
    guardLeaving((leave) => {
      held.push(leave);
    }),
  );
  return held;
}

beforeEach(() => {
  at("/");
});

afterEach(() => {
  for (const release of releases.splice(0)) release();
  cleanup();
  vi.useRealTimers();
  window.localStorage.clear();
  window.sessionStorage.clear();
});

describe("R1754000 a page that holds work a move would lose is asked before it is left", () => {
  it("R1754000 a guard holds every navigate off its page and hands over the move; a forced move and a released guard go at once", () => {
    at(paths.collection);
    const held = guard();

    expect(navigate("/decks")).toBe(false);
    expect(window.location.pathname).toBe(paths.collection);
    expect(held).toHaveLength(1);

    expect(navigate(paths.collection)).toBe(true);
    expect(held).toHaveLength(1);

    held[0]?.();
    expect(window.location.pathname).toBe("/decks");

    expect(navigate(paths.play, { force: true })).toBe(true);
    expect(window.location.pathname).toBe(paths.play);
    expect(held).toHaveLength(1);

    for (const release of releases.splice(0)) release();
    expect(navigate("/decks")).toBe(true);
    expect(window.location.pathname).toBe("/decks");
  });

  it("R1754000 leaveFirst runs at once unguarded, else through the hold", () => {
    at(paths.collection);
    const ran = vi.fn();

    expect(leaveFirst(ran)).toBe(true);
    expect(ran).toHaveBeenCalledTimes(1);

    const held = guard();
    expect(leaveFirst(ran)).toBe(false);
    expect(ran).toHaveBeenCalledTimes(1);
    expect(held).toHaveLength(1);

    held[0]?.();
    expect(ran).toHaveBeenCalledTimes(2);

    for (const release of releases.splice(0)) release();
    expect(leaveFirst(ran)).toBe(true);
    expect(ran).toHaveBeenCalledTimes(3);
  });

  it("R1754000 useLeaveGuard holds a move while its screen has work at stake, and lets go once it has none", () => {
    at(paths.collection);
    const { result, rerender, unmount } = renderHook(({ atStake }: { atStake: boolean }) => useLeaveGuard(atStake), {
      initialProps: { atStake: true },
    });
    expect(result.current[0]).toBeNull();

    // At stake: the move is held for the screen to ask about, and the page stays.
    act(() => {
      expect(navigate("/decks")).toBe(false);
    });
    expect(window.location.pathname).toBe(paths.collection);
    expect(result.current[0]).not.toBeNull();

    // Staying drops the held move; the guard still holds the next one, and letting it go makes it.
    act(() => {
      result.current[1](null);
    });
    expect(result.current[0]).toBeNull();
    act(() => {
      navigate("/decks");
    });
    act(() => {
      result.current[0]?.leave();
    });
    expect(window.location.pathname).toBe("/decks");

    // Nothing at stake: the guard is released and the held move dropped, so a move goes at once.
    act(() => {
      navigate(paths.play);
    });
    expect(result.current[0]).not.toBeNull();
    rerender({ atStake: false });
    expect(result.current[0]).toBeNull();
    expect(navigate(paths.play)).toBe(true);
    expect(window.location.pathname).toBe(paths.play);

    // At stake again, then unmounted: the guard goes with the screen.
    rerender({ atStake: true });
    unmount();
    expect(navigate(paths.collection)).toBe(true);
    expect(window.location.pathname).toBe(paths.collection);
  });

  it("R1754000 useLeaveGuard holds a move made as soon as its screen is on the page", () => {
    at(paths.collection);
    const moved: boolean[] = [];
    function Guarded(): ReactElement {
      const [leaving] = useLeaveGuard(true);
      return <p data-testid="asked">{leaving === null ? "no" : "yes"}</p>;
    }
    function Page(): ReactElement {
      useLayoutEffect(() => {
        moved.push(navigate("/decks"));
      }, []);
      return <Guarded />;
    }
    render(<Page />);
    expect(moved).toEqual([false]);
    expect(window.location.pathname).toBe(paths.collection);
    expect(screen.getByTestId("asked")).toHaveTextContent("yes");
  });

  it("R1754000 useLeaveGuard holds from the frame that draws the stake, and lets go in the one that ends it", () => {
    const moved: boolean[] = [];
    function Page({ atStake }: { atStake: boolean }) {
      useLeaveGuard(atStake);
      return null;
    }
    // A press can land once the frame is drawn, before React runs passive effects: a parent's layout effect is there.
    function Press({ atStake }: { atStake: boolean }) {
      useLayoutEffect(() => {
        moved.push(leaveFirst(() => undefined));
      }, [atStake]);
      return <Page atStake={atStake} />;
    }
    const { rerender } = render(<Press atStake />);
    expect(moved).toEqual([false]);
    rerender(<Press atStake={false} />);
    expect(moved).toEqual([false, true]);
  });

  it("R1754000 the browser's Back off a guarded page puts its address back, and the held move goes back unheld", async () => {
    at("/decks");
    window.history.pushState(null, "", paths.collection);
    const { result } = renderHook(() => usePathname());
    const held = guard();

    await traverse(() => {
      window.history.back();
    });
    expect(window.location.pathname).toBe(paths.collection);
    expect(result.current).toBe(paths.collection);
    expect(held).toHaveLength(1);

    await traverse(() => {
      held[0]?.();
    });
    expect(window.location.pathname).toBe("/decks");
    expect(result.current).toBe("/decks");
    expect(held).toHaveLength(1);
  });

  it("R1754000 the browser's Forward off a guarded page is held too, and the held move goes forward", async () => {
    at(paths.collection);
    window.history.pushState(null, "", "/decks");
    await traverse(() => {
      window.history.back();
    });
    const { result } = renderHook(() => usePathname());
    const held = guard();
    expect(result.current).toBe(paths.collection);

    await traverse(() => {
      window.history.forward();
    });
    expect(window.location.pathname).toBe(paths.collection);
    expect(result.current).toBe(paths.collection);
    expect(held).toHaveLength(1);

    await traverse(() => {
      held[0]?.();
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(window.location.pathname).toBe("/decks");
    expect(result.current).toBe("/decks");
    expect(held).toHaveLength(1);
  });

  it("R1754000 a held browser move made once goes once", async () => {
    at("/decks");
    window.history.pushState(null, "", paths.collection);
    renderHook(() => usePathname());
    const held = guard();
    await traverse(() => {
      window.history.back();
    });

    const back = vi.spyOn(window.history, "back");
    await traverse(() => {
      held[0]?.();
    });
    expect(window.location.pathname).toBe("/decks");
    expect(back).toHaveBeenCalledTimes(1);
    held[0]?.();
    expect(back).toHaveBeenCalledTimes(1);
    back.mockRestore();
  });

  it("R1754000 a pairing's move off a guarded page is held, and the queue is left neither waiting nor announcing", async () => {
    vi.useFakeTimers();
    signIn();
    rememberQueued("bo1");
    at(paths.collection);
    const held = guard();
    const read = vi.fn<(token: string) => Promise<MeResponse>>().mockResolvedValue(me("m-9"));

    render(<Follower path={paths.collection} read={read} />);
    await advance(0);
    expect(screen.getByTestId("found")).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(readQueued()).toBeNull();

    await advance(MATCH_FOUND_NAV_DELAY_MS);
    expect(held).toHaveLength(1);
    expect(window.location.pathname).toBe(paths.collection);
    expect(screen.queryByTestId("found")).toBeNull();

    const reads = read.mock.calls.length;
    await advance(SERIES_POLL_SECONDS * 1000 * 3);
    expect(read).toHaveBeenCalledTimes(reads);

    act(() => {
      held[0]?.();
    });
    expect(window.location.pathname).toBe("/match/m-9");
  });
});
