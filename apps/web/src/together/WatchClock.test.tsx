// R3205000: the watched turn clock (#2974) stands still while the tab is hidden and draws the
// caught-up time the moment the tab shows again. Nothing changes while the tab is visible.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetVisibility, setVisibility } from "../test/setup.ts";
import { WATCH_CLOCK_TICK_MS } from "./config.ts";
import { watchClockOf, WatchClock } from "./WatchClock.tsx";
import { watchTestid } from "./testids.ts";

const MINUTE_MS = 60_000;

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  resetVisibility();
});

/** #2974: the clock reads `performance.now()` and repaints on an interval, so both are faked with the timeouts. */
function fakeClockTimers(): void {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "performance"] });
}

/** Advance fake time and let React's updates settle. */
async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function clockText(): string | null {
  return screen.getByTestId(watchTestid.clock).textContent;
}

describe("R3205000 the watched turn clock on a hidden tab", () => {
  it("R3205000 a hidden tab's ticks draw nothing", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("60s");
    act(() => {
      setVisibility("hidden");
    });
    await advance(8 * WATCH_CLOCK_TICK_MS);
    expect(clockText()).toBe("60s");
  });

  it("R3205000 a visible tab's clock advances as today", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("60s");
    await advance(10_000);
    expect(clockText()).toBe("50s");
    expect(screen.getByTestId(watchTestid.clock).getAttribute("data-remaining-ms")).toBe("50000");
  });

  it("R3205000 showing the tab draws the caught-up time at once", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    act(() => {
      setVisibility("hidden");
    });
    await advance(10_000);
    expect(clockText()).toBe("60s");
    act(() => {
      setVisibility("visible");
    });
    expect(clockText()).toBe("50s");
    expect(screen.getByTestId(watchTestid.clock).getAttribute("data-remaining-ms")).toBe("50000");
  });

  it("#2974 a new reading prop resets the clock", async () => {
    fakeClockTimers();
    const shown = render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    await advance(10_000);
    expect(clockText()).toBe("50s");
    shown.rerender(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("60s");
    await advance(1_000);
    expect(clockText()).toBe("59s");
  });

  it("R6516000 a tick redraws even when Date.now() has not moved since the last draw", async () => {
    fakeClockTimers();
    vi.spyOn(Date, "now").mockReturnValue(0);
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    await advance(10_000);
    expect(clockText()).toBe("50s");
  });
});
