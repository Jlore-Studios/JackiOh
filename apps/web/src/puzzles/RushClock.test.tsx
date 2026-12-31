// The Rush clock's repaint pace: whole seconds, so once a second is the pace, like the match
// clock's slow tick. Commits are counted with a Profiler, never the clock calls, so what is counted
// is the repaint.

import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { secondsLeft } from "../game/clockUrgency.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { resetVisibility } from "../test/setup.ts";
import { RUSH_TICK_MS } from "./config.ts";
import { RushClock } from "./RushClock.tsx";
import { puzzlesTestid } from "./testids.ts";

const NOW = 1_700_000_000_000;
const WINDOW_MS = 10 * 1_000;
/** Finer than the pace, so no tick shares a step with another. */
const STEP_MS = 250;
/** The server's clock runs ahead of the device's by this much; non-zero so the skew path is read. */
const SKEW = 350;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
});

function clockText(): string | null {
  return screen.getByTestId(puzzlesTestid.rushClock).textContent;
}

function urgent(): string | null {
  return screen.getByTestId(puzzlesTestid.rushClock).getAttribute("data-urgent");
}

/** Fake time in small steps, each its own `act`: one `act` would batch every tick into a single commit. */
function advance(ms: number): void {
  for (let spent = 0; spent < ms; spent += STEP_MS) {
    act(() => {
      vi.advanceTimersByTime(STEP_MS);
    });
  }
}

/** Commits of the clock over `ms` of fake time, after its first paint has settled. */
function commitsOver(deadline: number, skew: number, ms: number): number {
  let commits = 0;
  render(
    <Profiler id="rush-clock" onRender={() => (commits += 1)}>
      <RushClock deadline={deadline} skew={skew} />
    </Profiler>,
  );
  const settled = commits;
  advance(ms);
  return commits - settled;
}

/** What the clock prints for `deadline` right now, through its own whole-second math. */
function shown(deadline: number, skew: number): string {
  return minuteSecondText(secondsLeft(deadline - (Date.now() + skew)));
}

describe("the Rush clock's repaint pace", () => {
  it("the Rush clock repaints once a second", () => {
    const commits = commitsOver(NOW + 120_000, SKEW, WINDOW_MS);
    expect(commits).toBe(WINDOW_MS / RUSH_TICK_MS);
    expect(commits).toBeLessThanOrEqual(10);
  });

  it("each repaint shows the whole seconds left at that moment", () => {
    const deadline = NOW + 44_300;
    render(<RushClock deadline={deadline} skew={SKEW} />);
    expect(clockText()).toContain(shown(deadline, SKEW));
    for (let step = 0; step < 5; step += 1) {
      advance(1_000);
      expect(clockText()).toContain(shown(deadline, SKEW));
    }
  });

  it("the clock turns urgent within a second of its threshold", () => {
    // 34.3 s on the server's clock, 33.95 s as the clock reads it: past the 30 s urgent line,
    // and off the whole second so the lag is exercised.
    const deadline = NOW + 34_300;
    render(<RushClock deadline={deadline} skew={SKEW} />);
    expect(urgent()).toBe("false");
    // 30.95 s as read: past the threshold in wall time only at 3.95 s, so still calm.
    advance(3_000);
    expect(urgent()).toBe("false");
    // 29.95 s as read: the tick after the crossing caught it, within a second.
    advance(1_000);
    expect(urgent()).toBe("true");
    expect(clockText()).toContain(shown(deadline, SKEW));
  });
});
