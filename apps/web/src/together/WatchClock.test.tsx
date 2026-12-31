// R3205000: the watched turn clock (#2974) stands still while the tab is hidden and draws the
// caught-up time the moment the tab shows again. Nothing changes while the tab is visible.

import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { secondsLeft } from "../game/clockUrgency.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { WATCH_CLOCK_TICK_MS } from "./config.ts";
import { watchClockOf, WatchClock, type WatchClockReading } from "./WatchClock.tsx";
import { watchTestid } from "./testids.ts";

const MINUTE_MS = 60_000;
const WINDOW_MS = 10_000;
/** Finer than the pace, so no tick shares a step with another. */
const STEP_MS = 250;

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

async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function clockText(): string | null {
  return screen.getByTestId(watchTestid.clock).textContent;
}

/** A frame's reading; a clock value always makes one. */
function readingOf(ms: number): WatchClockReading {
  const reading = watchClockOf(ms);
  if (reading === null) throw new Error("a clock value always makes a reading");
  return reading;
}

/** Fake time in small steps, each its own `act`: one `act` would batch every tick into a single commit. */
async function advanceSteps(ms: number): Promise<void> {
  for (let spent = 0; spent < ms; spent += STEP_MS) {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(STEP_MS);
    });
  }
}

/** Commits of the clock over `ms` of fake time, after its first paint has settled. */
async function commitsOver(reading: WatchClockReading, ms: number): Promise<number> {
  let commits = 0;
  render(
    <Profiler id="watch-clock" onRender={() => (commits += 1)}>
      <WatchClock reading={reading} />
    </Profiler>,
  );
  const settled = commits;
  await advanceSteps(ms);
  return commits - settled;
}

/** What the clock prints for `reading` right now, through its own whole-second math. */
function shown(reading: WatchClockReading): string {
  return minuteSecondText(secondsLeft(Math.max(0, reading.ms - Math.max(0, performance.now() - reading.at))));
}

describe("R3205000 the watched turn clock on a hidden tab", () => {
  it("R3205000 a hidden tab's ticks draw nothing", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("1:00");
    act(() => {
      setVisibility("hidden");
    });
    await advance(8 * WATCH_CLOCK_TICK_MS);
    expect(clockText()).toBe("1:00");
  });

  it("R3205000 a visible tab's clock advances as today", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("1:00");
    await advance(10_000);
    expect(clockText()).toBe("0:50");
    expect(screen.getByTestId(watchTestid.clock).getAttribute("data-remaining-ms")).toBe("50000");
  });

  it("R3205000 showing the tab draws the caught-up time at once", async () => {
    fakeClockTimers();
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    act(() => {
      setVisibility("hidden");
    });
    await advance(10_000);
    expect(clockText()).toBe("1:00");
    act(() => {
      setVisibility("visible");
    });
    expect(clockText()).toBe("0:50");
    expect(screen.getByTestId(watchTestid.clock).getAttribute("data-remaining-ms")).toBe("50000");
  });

  it("#2974 a new reading prop resets the clock", async () => {
    fakeClockTimers();
    const shown = render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    await advance(10_000);
    expect(clockText()).toBe("0:50");
    shown.rerender(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    expect(clockText()).toBe("1:00");
    await advance(1_000);
    expect(clockText()).toBe("0:59");
  });

  it("R6516000 a tick redraws even when Date.now() has not moved since the last draw", async () => {
    fakeClockTimers();
    vi.spyOn(Date, "now").mockReturnValue(0);
    render(<WatchClock reading={watchClockOf(MINUTE_MS)} />);
    await advance(10_000);
    expect(clockText()).toBe("0:50");
  });
});

describe("the watched clock's repaint pace", () => {
  it("the watched clock repaints once a second", async () => {
    fakeClockTimers();
    const commits = await commitsOver(readingOf(MINUTE_MS), WINDOW_MS);
    expect(commits).toBe(WINDOW_MS / WATCH_CLOCK_TICK_MS);
    expect(commits).toBeLessThanOrEqual(10);
  });

  it("each repaint shows the whole seconds left at that moment", async () => {
    fakeClockTimers();
    const reading = readingOf(MINUTE_MS);
    render(<WatchClock reading={reading} />);
    expect(clockText()).toBe(shown(reading));
    for (let step = 0; step < 5; step += 1) {
      await advanceSteps(1_000);
      expect(clockText()).toBe(shown(reading));
    }
  });
});
