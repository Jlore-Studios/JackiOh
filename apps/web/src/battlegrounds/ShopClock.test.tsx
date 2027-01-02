// The shop clock's repaint pace: whole seconds, so once a second is the pace, like the match
// clock's slow tick. Commits are counted with a Profiler, never the clock calls, so what is counted
// is the repaint.

import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { formatClock } from "../game/Clock.tsx";
import { resetVisibility } from "../test/setup.ts";
import { CLOCK_TICK_MS } from "./config.ts";
import { ShopClock } from "./ShopClock.tsx";
import { bgTestid } from "./testids.ts";

const NOW = 1_700_000_000_000;
const WINDOW_MS = 10 * 1_000;
/** Finer than the pace, so no tick shares a step with another. */
const STEP_MS = 250;

/** The monotonic reading the tests drive by hand while the wall clock steps. */
let monoNow = 1_000_000;
const monotonic = (): number => monoNow;

beforeEach(() => {
  monoNow = 1_000_000;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
});

function clockText(): string | null {
  return screen.getByTestId(bgTestid.clock).textContent;
}

function urgent(): string | null {
  return screen.getByTestId(bgTestid.clock).getAttribute("data-urgent");
}

/** Fake time in small steps, each its own `act`: one `act` would batch every tick into a single commit. */
function advance(ms: number): void {
  for (let spent = 0; spent < ms; spent += STEP_MS) {
    monoNow += STEP_MS;
    act(() => {
      vi.advanceTimersByTime(STEP_MS);
    });
  }
}

/** Commits of the clock over `ms` of fake time, after its first paint has settled. */
function commitsOver(deadline: number | null, ms: number): number {
  let commits = 0;
  render(
    <Profiler id="shop-clock" onRender={() => (commits += 1)}>
      <ShopClock deadline={deadline} monotonic={monotonic} />
    </Profiler>,
  );
  const settled = commits;
  advance(ms);
  return commits - settled;
}

describe("the shop clock's repaint pace", () => {
  it("the shop clock repaints once a second", () => {
    const commits = commitsOver(monoNow + 60_000, WINDOW_MS);
    expect(commits).toBe(WINDOW_MS / CLOCK_TICK_MS);
    expect(commits).toBeLessThanOrEqual(10);
  });

  it("each repaint shows the whole seconds left at that moment", () => {
    const deadline = monoNow + 14_300;
    render(<ShopClock deadline={deadline} monotonic={monotonic} />);
    expect(clockText()).toContain(formatClock(deadline - monoNow));
    for (let step = 0; step < 5; step += 1) {
      advance(1_000);
      expect(clockText()).toContain(formatClock(deadline - monoNow));
    }
  });

  it("the clock turns urgent within a second of its threshold", () => {
    // 14.3 s left: past the 10 s urgent line, and off the whole second so the lag is exercised.
    const deadline = monoNow + 14_300;
    render(<ShopClock deadline={deadline} monotonic={monotonic} />);
    expect(urgent()).toBeNull();
    // 10.3 s left: past the threshold in wall time only at 4.3 s, so still calm.
    advance(4_000);
    expect(urgent()).toBeNull();
    // 9.3 s left: the tick after the crossing caught it, within a second.
    advance(1_000);
    expect(urgent()).toBe("true");
    expect(clockText()).toContain(formatClock(deadline - monoNow));
  });

  it("names the countdown visibly as Time left", () => {
    const deadline = monoNow + 30_000;
    render(<ShopClock deadline={deadline} monotonic={monotonic} />);
    const clock = screen.getByTestId(bgTestid.clock);
    expect(clock.getAttribute("role")).toBe("timer");
    expect(clock.getAttribute("aria-label")).toBe("Time left");
    const label = clock.querySelector(".bg-clock__label");
    expect(label).not.toBeNull();
    expect(label?.textContent).toBe("Time left");
    expect(label?.getAttribute("aria-hidden")).toBe("true");
    expect(clock.textContent).toContain("Time left");
    expect(clock.textContent).toContain(formatClock(deadline - monoNow));
  });

  it("65 seconds left reads 1:05", () => {
    render(<ShopClock deadline={monoNow + 65_000} monotonic={monotonic} />);
    expect(clockText()).toContain("1:05");
  });

  it("a wall-clock step moves neither the readout nor its urgency", () => {
    const deadline = monoNow + 65_000;
    render(<ShopClock deadline={deadline} monotonic={monotonic} />);
    const before = clockText();
    expect(before).toContain("1:05");
    act(() => {
      vi.setSystemTime(NOW + 120_000);
      vi.advanceTimersByTime(1_000);
    });
    expect(clockText()).toBe(before);
    act(() => {
      vi.setSystemTime(NOW - 120_000);
      vi.advanceTimersByTime(1_000);
    });
    expect(clockText()).toBe(before);
    expect(urgent()).toBeNull();
  });

  it("no deadline draws nothing and runs no tick", () => {
    expect(commitsOver(null, WINDOW_MS)).toBe(0);
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
  });
});
