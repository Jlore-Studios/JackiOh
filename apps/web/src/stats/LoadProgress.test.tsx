// R5186000, R5219000: the card statistics' load progress on /stats (stats/LoadProgress.tsx).

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiUnreachableError, type StatsLoading } from "../net/api.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import {
  STATS_LOADING_AFTER_MS,
  STATS_LOADING_GUESS_MS,
  STATS_LOADING_POLL_MS,
  STATS_LOADING_SHARE_AT_EXPECTED,
  STATS_LOADING_SHARE_MAX,
  STATS_LOADING_TICK_MS,
} from "./config.ts";
import { askAgain, clockOf, type LoadCarry, loadShare, loadWords, StatsLoadProgress } from "./LoadProgress.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

/** Halfway through the time to expect, on the card totals. */
const HALFWAY: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 31_000, expectedMs: 62_000, loadedAgoMs: null };

/** No load under way, the last one having taken a minute and two seconds. */
const AT_REST: StatsLoading = { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: 62_000, loadedAgoMs: null };

/** How long a test waits on the bar before it calls it stuck. */
const SLOW = { timeout: 10_000 } as const;

/** Thirty minutes, the longest load these tests follow. */
const HALF_HOUR_MS = 1_800_000;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  resetVisibility();
});

/** The bar's fill, as the percentage its width draws. */
function drawn(): number {
  const fill = screen.getByRole("progressbar").firstElementChild;
  return fill instanceof HTMLElement ? Number.parseFloat(fill.style.width) : Number.NaN;
}

/** Moves the page's clock on by `ms`, letting what it wakes run. */
async function wait(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

/** A server that never answers the bar's asks, each given up when its request is cancelled; how many it was sent. */
function unansweredAsks(): { sent: () => number } {
  let sent = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn(
      (_url: string, init?: RequestInit) =>
        new Promise<Response>((_resolve, reject) => {
          sent += 1;
          init?.signal?.addEventListener("abort", () => reject(new DOMException("cancelled", "AbortError")), {
            once: true,
          });
        }),
    ),
  );
  return { sent: () => sent };
}

describe("R5219000 the card statistics' load progress always moves", () => {
  it("R5219000 rises on every tick, ever slower, three quarters of the way at the time to expect, never full", () => {
    const atExpected = STATS_LOADING_SHARE_MAX * STATS_LOADING_SHARE_AT_EXPECTED;
    expect(loadShare(62_000, 62_000)).toBeCloseTo(atExpected);
    expect(loadShare(STATS_LOADING_GUESS_MS, null)).toBeCloseTo(atExpected);
    expect(loadShare(0, 62_000)).toBe(0);
    let before = 0;
    let step = Infinity;
    for (let ms = STATS_LOADING_TICK_MS; ms <= HALF_HOUR_MS; ms += STATS_LOADING_TICK_MS) {
      const share = loadShare(ms, 62_000);
      expect(share).toBeGreaterThan(before);
      expect(share - before).toBeLessThanOrEqual(step);
      expect(share).toBeLessThan(STATS_LOADING_SHARE_MAX);
      step = share - before;
      before = share;
    }
  });

  it("R5219000 says the step and the time, and almost done past the time to expect", () => {
    expect(clockOf(62_000)).toBe("1:02");
    expect(clockOf(305_000)).toBe("5:05");
    expect(loadWords(HALFWAY, 31_000)).toBe("Step 2 of 3: Reading the card totals · 0:31 of about 1:02");
    expect(loadWords(HALFWAY, 90_000)).toBe("Step 2 of 3: Reading the card totals · 1:30 · almost done");
    expect(loadWords({ ...HALFWAY, step: 1, expectedMs: null }, 31_000)).toBe(
      "Step 1 of 3: Reading the games played · 0:31 so far",
    );
    expect(loadWords(null, 12_000)).toBe("Loading card statistics… · 0:12 so far");
  });

  it("#6844 the step line and the m:ss clock read in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(clockOf(62_000)).toBe(`${arabicDigits(1)}:${arabicDigits("02")}`);
      expect(loadWords(HALFWAY, 31_000)).toBe(
        `Step ${arabicDigits(2)} of ${arabicDigits(3)}: Reading the card totals · ${arabicDigits("0")}:${arabicDigits(31)} of about ${arabicDigits(1)}:${arabicDigits("02")}`,
      );
    } finally {
      restore();
    }
  });

  it("R5186000 asks again after a read that found no answer in time only while the server reports a load", async () => {
    const timedOut = new ApiUnreachableError(new Error("no answer within 75 s"));
    await expect(askAgain(timedOut, () => Promise.resolve(HALFWAY))).resolves.toBe(true);
    await expect(askAgain(timedOut, () => Promise.resolve(AT_REST))).resolves.toBe(false);
    await expect(askAgain(timedOut, () => Promise.reject(new Error("down")))).resolves.toBe(false);
    await expect(askAgain(new Error("500"), () => Promise.resolve(HALFWAY))).resolves.toBe(false);
  });

  it("R5219000 the bar shows after the wait before the server answers, and grows on every tick", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    // The server never answers: the bar runs on the page's clock alone.
    const unanswered: ((answer: Response) => void)[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(
        () =>
          new Promise<Response>((resolve) => {
            unanswered.push(resolve);
          }),
      ),
    );
    render(<StatsLoadProgress carryRef={{ current: null }} />);
    expect(screen.queryByRole("progressbar")).toBeNull();
    await wait(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(screen.getByText(/^Loading card statistics… · 0:0\d so far$/u)).toBeTruthy();
    const widths = [drawn()];
    for (let tick = 0; tick < 5; tick += 1) {
      await wait(STATS_LOADING_TICK_MS);
      widths.push(drawn());
    }
    widths.forEach((width, i) => {
      if (i > 0) expect(width).toBeGreaterThan(widths[i - 1] ?? Infinity);
    });
  }, SLOW.timeout);

  it("R5219000 the bar follows the server's load and never draws less when an answer would lower it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(() => {
        asked += 1;
        return Promise.resolve(new Response(JSON.stringify(asked === 1 ? HALFWAY : AT_REST), { status: 200 }));
      }),
    );
    render(<StatsLoadProgress carryRef={{ current: null }} />);
    await wait(STATS_LOADING_AFTER_MS);
    await vi.waitFor(() => {
      expect(screen.getByText(/^Step 2 of 3: Reading the card totals · 0:3\d of about 1:02$/u)).toBeTruthy();
    }, SLOW);
    const high = drawn();
    expect(high).toBeGreaterThan(50);
    await wait(STATS_LOADING_POLL_MS);
    await vi.waitFor(() => {
      expect(screen.getByText(/^Loading card statistics… · /u)).toBeTruthy();
    }, SLOW);
    expect(drawn()).toBeGreaterThanOrEqual(high);
  }, SLOW.timeout);

  it("R5219000 a failed ask leaves the bar on its own clock and the poll goes on", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(() => {
        asked += 1;
        return Promise.reject(new TypeError("Failed to fetch"));
      }),
    );
    render(<StatsLoadProgress carryRef={{ current: null }} />);
    await wait(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(asked).toBe(1);
    const widths = [drawn()];
    for (let poll = 2; poll <= 3; poll += 1) {
      await wait(STATS_LOADING_POLL_MS);
      expect(asked).toBe(poll);
      widths.push(drawn());
    }
    expect(screen.getByText(/^Loading card statistics… · 0:0\d so far$/u)).toBeTruthy();
    widths.forEach((width, i) => {
      if (i > 0) expect(width).toBeGreaterThan(widths[i - 1] ?? Infinity);
    });
  }, SLOW.timeout);

  it("R5186000 the bar asks nothing more once it leaves", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const asks = unansweredAsks();
    const shown = render(<StatsLoadProgress carryRef={{ current: null }} />);
    await wait(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(asks.sent()).toBe(1);
    shown.unmount();
    await wait(3 * STATS_LOADING_POLL_MS);
    expect(asks.sent()).toBe(1);
    expect(vi.getTimerCount()).toBe(0);

    // A bar that leaves before its wait is up asks nothing at all.
    const early = unansweredAsks();
    const brief = render(<StatsLoadProgress carryRef={{ current: null }} />);
    await wait(STATS_LOADING_AFTER_MS - STATS_LOADING_TICK_MS);
    brief.unmount();
    await wait(STATS_LOADING_AFTER_MS + STATS_LOADING_POLL_MS);
    expect(early.sent()).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  }, SLOW.timeout);

  it("R5219000 R3205000 a hidden tab neither asks nor redraws, and catches up at once on show", async () => {
    vi.useFakeTimers();
    // Every ask fails, so the bar runs on the page's own clock and the ask chain keeps polling.
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(() => {
        asked += 1;
        return Promise.reject(new TypeError("Failed to fetch"));
      }),
    );
    render(<StatsLoadProgress carryRef={{ current: null }} />);
    const since = Date.now();
    await wait(STATS_LOADING_AFTER_MS + STATS_LOADING_TICK_MS);
    expect(asked).toBe(1);
    const before = drawn();
    expect(before).toBeGreaterThan(0);
    act(() => {
      setVisibility("hidden");
    });
    await wait(3 * STATS_LOADING_POLL_MS);
    expect(asked, "hidden: no server reads").toBe(1);
    expect(drawn(), "hidden: no redraws").toBe(before);
    act(() => {
      setVisibility("visible");
    });
    await wait(0);
    expect(asked, "showing reads at once").toBe(2);
    const after = drawn();
    // R5219000: the bar never draws less, and the wake draws what continuous ticking would show.
    expect(after).toBeGreaterThanOrEqual(before);
    expect(after).toBeCloseTo(loadShare(Date.now() - since, null) * 100, 9);
    await wait(STATS_LOADING_POLL_MS);
    expect(asked, "the ask's pace starts over").toBe(3);
  });

  it("R5219000 R3205000 a wake while an ask is in flight starts no second ask chain", async () => {
    vi.useFakeTimers();
    // The server holds the first ask open until the test answers it; later asks fail at once.
    let asked = 0;
    let holdFirst = true;
    const pending: ((answer: Response) => void)[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(() => {
        asked += 1;
        if (!holdFirst) return Promise.reject(new TypeError("Failed to fetch"));
        return new Promise<Response>((resolve) => {
          pending.push(resolve);
        });
      }),
    );
    render(<StatsLoadProgress carryRef={{ current: null }} />);
    await wait(STATS_LOADING_AFTER_MS);
    expect(asked).toBe(1);
    // The first ask is still in flight: leaving and showing the tab must not start a second one,
    // or both completions would each arm a timer and two chains would poll forever.
    act(() => {
      setVisibility("hidden");
    });
    act(() => {
      setVisibility("visible");
    });
    await wait(0);
    expect(asked, "wake while an ask runs sends no second ask").toBe(1);
    holdFirst = false;
    await act(async () => {
      pending[0]?.(new Response(JSON.stringify(HALFWAY), { status: 200 }));
    });
    await wait(STATS_LOADING_POLL_MS);
    expect(asked, "one chain polls on").toBe(2);
    await wait(STATS_LOADING_POLL_MS);
    expect(asked, "no second chain doubles the pace").toBe(3);
  });

  it("R5219000 the bar draws no less, and at once, when it mounts again while the page's read still waits", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    unansweredAsks();
    const carryRef: { current: LoadCarry | null } = { current: null };
    const first = render(<StatsLoadProgress carryRef={carryRef} />);
    await wait(STATS_LOADING_AFTER_MS + 5 * STATS_LOADING_TICK_MS);
    const before = drawn();
    first.unmount();
    // The page's tab is left for a while, then opened again: the same read still waits.
    await wait(2 * STATS_LOADING_POLL_MS);
    render(<StatsLoadProgress carryRef={carryRef} />);
    await wait(0);
    const again = drawn();
    expect(again).toBeGreaterThanOrEqual(before);
    await wait(STATS_LOADING_TICK_MS);
    expect(drawn()).toBeGreaterThan(again);
  }, SLOW.timeout);
});
