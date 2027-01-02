// The Rush clock's repaint pace: whole seconds, so once a second is the pace, like the match
// clock's slow tick. Commits are counted with a Profiler, never the clock calls, so what is counted
// is the repaint.

import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { secondsLeft } from "../game/clockUrgency.ts";
import { minuteSecondText } from "../game/countWords.ts";
import { DeadlineAlarm } from "../game/DeadlineAlarm.tsx";
import { pass, watchAlarm, type AlarmWatch } from "../test/deadlineAlarm.ts";
import { resetVisibility } from "../test/setup.ts";
import { RUSH_TICK_MS, RUSH_URGENT_MS } from "./config.ts";
import { RushClock } from "./RushClock.tsx";
import { puzzlesTestid } from "./testids.ts";

const NOW = 1_700_000_000_000;
const WINDOW_MS = 10 * 1_000;
/** Finer than the pace, so no tick shares a step with another. */
const STEP_MS = 250;

/** The monotonic reading the tests drive by hand while the wall clock steps. */
let monoNow = 1_000_000;
const monotonic = (): number => monoNow;

let alarm: AlarmWatch;

beforeEach(() => {
  monoNow = 1_000_000;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
  vi.setSystemTime(NOW);
  alarm = watchAlarm();
});

afterEach(() => {
  cleanup();
  alarm.restore();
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
    monoNow += STEP_MS;
    act(() => {
      vi.advanceTimersByTime(STEP_MS);
    });
  }
}

/** Commits of the clock over `ms` of fake time, after its first paint has settled. */
function commitsOver(deadline: number, ms: number): number {
  let commits = 0;
  render(
    <Profiler id="rush-clock" onRender={() => (commits += 1)}>
      <RushClock deadline={deadline} monotonic={monotonic} />
    </Profiler>,
  );
  const settled = commits;
  advance(ms);
  return commits - settled;
}

/** What the clock prints for `deadline` right now, through its own whole-second math. */
function shown(deadline: number): string {
  return minuteSecondText(secondsLeft(deadline - monoNow));
}

describe("the Rush clock's repaint pace", () => {
  it("the Rush clock repaints once a second", () => {
    const commits = commitsOver(monoNow + 120_000, WINDOW_MS);
    expect(commits).toBe(WINDOW_MS / RUSH_TICK_MS);
    expect(commits).toBeLessThanOrEqual(10);
  });

  it("each repaint shows the whole seconds left at that moment", () => {
    const deadline = monoNow + 44_300;
    render(<RushClock deadline={deadline} monotonic={monotonic} />);
    expect(clockText()).toContain(shown(deadline));
    for (let step = 0; step < 5; step += 1) {
      advance(1_000);
      expect(clockText()).toContain(shown(deadline));
    }
  });

  it("the clock turns urgent within a second of its threshold", () => {
    // 34.3 s left, off the whole second so the lag is exercised.
    const deadline = monoNow + 34_300;
    render(<RushClock deadline={deadline} monotonic={monotonic} />);
    expect(urgent()).toBe("false");
    advance(3_000);
    expect(urgent()).toBe("false");
    // 29.3 s left: the tick after the crossing caught it, within a second.
    advance(2_000);
    expect(urgent()).toBe("true");
    expect(clockText()).toContain(shown(deadline));
  });

  it("a wall-clock step moves neither the readout nor its urgency", () => {
    const deadline = monoNow + 44_300;
    render(<RushClock deadline={deadline} monotonic={monotonic} />);
    const before = clockText();
    const calm = urgent();
    expect(before).toContain(shown(deadline));
    expect(calm).toBe("false");
    act(() => {
      vi.setSystemTime(NOW + 60_000);
      vi.advanceTimersByTime(RUSH_TICK_MS);
    });
    expect(clockText()).toBe(before);
    expect(urgent()).toBe(calm);
    act(() => {
      vi.setSystemTime(NOW - 60_000);
      vi.advanceTimersByTime(RUSH_TICK_MS);
    });
    expect(clockText()).toBe(before);
    expect(urgent()).toBe(calm);
  });

  it("a wall-clock step adds no Rush alarm beat and skips none", async () => {
    const deadline = monoNow + 12_000;
    render(
      <>
        <RushClock deadline={deadline} monotonic={monotonic} />
        <DeadlineAlarm until={deadline} from={RUSH_URGENT_MS} monotonic={monotonic} />
      </>,
    );
    await pass(2_000);
    const beats = alarm.beats().length;
    expect(beats).toBeGreaterThan(0);
    const text = clockText();
    const wall = Date.now();
    act(() => {
      vi.setSystemTime(wall + 60_000);
    });
    await pass(2_000);
    expect(clockText()).toBe(text);
    expect(alarm.beats()).toHaveLength(beats);
    act(() => {
      vi.setSystemTime(wall - 60_000);
    });
    await pass(2_000);
    expect(clockText()).toBe(text);
    expect(alarm.beats()).toHaveLength(beats);
  });
});
