// The clock's repaint pace: once a second until a running turn clock reaches its last 35 seconds (the
// final stretch of R439 plus a lead-in), and five times a second there, while the fuse, any prompt
// or an unanswered mulligan line shows. An answered mulligan (R268) renders its shared countdown
// once a second. Presentation only: the text, urgency, fuse and alarms read the same.
// Commits are counted with a Profiler, never `monotonic` calls, so what is counted is the repaint.

import { Profiler } from "react";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MATCH_CEILING_MS } from "@jackioh/server-config";
import Clock, { readClock, type ClockFrame, type ClockProps } from "./Clock.tsx";
import {
  CLOCK_FAST_TICK_MS,
  CLOCK_SLOW_TICK_MS,
  MS_PER_SECOND,
  TURN_CLOCK_FINAL_MS,
  TURN_CLOCK_LEAD_MS,
} from "./clockConstants.ts";
import { tickMsFor } from "./clockUrgency.ts";

const NOW = 1_700_000_000_000;
const WINDOW_MS = 10 * MS_PER_SECOND;
const SLOW_RENDERS = WINDOW_MS / CLOCK_SLOW_TICK_MS;
/** Finer than the fast pace, so no tick shares a step with another. */
const STEP_MS = CLOCK_FAST_TICK_MS / 2;
const FAST_RENDERS = WINDOW_MS / CLOCK_FAST_TICK_MS;

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function frame(over: Partial<ClockFrame["clocks"]> = {}): ClockFrame {
  return {
    now: NOW,
    clocks: {
      turnDeadline: NOW + 60 * MS_PER_SECOND,
      promptDeadline: null,
      graceDeadline: { p1: null, p2: null },
      ceilingAt: NOW + MATCH_CEILING_MS,
      ...over,
    },
  };
}

function props(over: Partial<ClockProps> = {}): ClockProps {
  return { youMs: null, opponentMs: null, turn: 1, viewer: "p1", activePlayer: "p1", monotonic: () => 0, ...over };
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
function commitsOver(clockProps: ClockProps, ms: number): number {
  let commits = 0;
  render(
    <Profiler id="clock" onRender={() => (commits += 1)}>
      <Clock {...clockProps} />
    </Profiler>,
  );
  const settled = commits;
  advance(ms);
  return commits - settled;
}

describe("the clock's repaint pace", () => {
  it("R439 outside the last 35 seconds and any prompt the clock renders once a second", () => {
    const deadline = NOW + 60 * MS_PER_SECOND;
    expect(commitsOver(props({ frame: frame({ turnDeadline: deadline }) }), WINDOW_MS)).toBe(SLOW_RENDERS);
  });

  it("R439 inside the last 35 seconds it renders five times a second", () => {
    const own = commitsOver(props({ frame: frame({ turnDeadline: NOW + 20 * MS_PER_SECOND }) }), WINDOW_MS);
    expect(own).toBe(FAST_RENDERS);
    cleanup();
    // The opponent's turn, in the margin: no fuse, and not yet urgent, but the pace is already fast.
    const margin = TURN_CLOCK_FINAL_MS + TURN_CLOCK_LEAD_MS - 2 * MS_PER_SECOND;
    const theirs = commitsOver(
      props({ activePlayer: "p2", frame: frame({ turnDeadline: NOW + margin }) }),
      WINDOW_MS - MS_PER_SECOND,
    );
    expect(theirs).toBe(FAST_RENDERS - CLOCK_SLOW_TICK_MS / CLOCK_FAST_TICK_MS);
    expect(screen.getByTestId("turn-clock").getAttribute("data-urgency")).toBe("none");
  });

  it("R79 a prompt or the mulligan line keeps the fast pace, and a paused turn clock the slow one", () => {
    const far = NOW + 100 * MS_PER_SECOND;
    expect(commitsOver(props({ promptHolder: "p1", frame: frame({ promptDeadline: far }) }), WINDOW_MS)).toBe(FAST_RENDERS);
    cleanup();
    expect(commitsOver(props({ mulligan: true, frame: frame({ promptDeadline: far }) }), WINDOW_MS)).toBe(FAST_RENDERS);
    cleanup();
    expect(commitsOver(props({ youMs: 5_000, frame: frame({ turnDeadline: null }) }), WINDOW_MS)).toBe(SLOW_RENDERS);
  });

  it("R439 crossing 35 seconds switches the pace and no first beat is late", () => {
    const start = performance.now();
    const monotonic = (): number => performance.now() - start;
    let commits = 0;
    const { unmount } = render(
      <Profiler id="clock" onRender={() => (commits += 1)}>
        <Clock {...props({ monotonic, frame: frame({ turnDeadline: NOW + 40 * MS_PER_SECOND }) })} />
      </Profiler>,
    );
    const root = (): string => screen.getByTestId("clock-you").getAttribute("data-urgency") ?? "";
    expect(root()).toBe("none");
    // 40 s left: slow, one repaint a second down to 36 s.
    let before = commits;
    advance(4 * MS_PER_SECOND);
    expect(commits - before).toBe(4);
    // The repaint at 35 s left sees the lead-in and restarts the interval at the fast pace.
    advance(MS_PER_SECOND);
    before = commits;
    advance(MS_PER_SECOND);
    expect(commits - before).toBe(MS_PER_SECOND / CLOCK_FAST_TICK_MS);
    // 30.2 s left reads as before the stretch; 30 s left is "final", exactly as at the fixed pace.
    advance(3 * MS_PER_SECOND + MS_PER_SECOND - CLOCK_FAST_TICK_MS);
    expect(root()).toBe("none");
    advance(CLOCK_FAST_TICK_MS);
    expect(root()).toBe("final");
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("tickMsFor", () => {
  const readoutAt = (remainingMs: number | null, extra: Partial<ClockProps> = {}) =>
    readClock(props({ frame: frame({ turnDeadline: remainingMs === null ? null : NOW + remainingMs }), youMs: 9_000, ...extra }), 0);
  const edge = TURN_CLOCK_FINAL_MS + TURN_CLOCK_LEAD_MS;

  it("R439 is fast at 35 seconds and under, slow above", () => {
    expect(tickMsFor(readoutAt(edge + 1), null)).toBe(CLOCK_SLOW_TICK_MS);
    expect(tickMsFor(readoutAt(edge), null)).toBe(CLOCK_FAST_TICK_MS);
    expect(tickMsFor(readoutAt(TURN_CLOCK_FINAL_MS), null)).toBe(CLOCK_FAST_TICK_MS);
  });

  it("R439 is slow with no deadline, fast while the fuse or a prompt shows", () => {
    expect(tickMsFor(readoutAt(null), null)).toBe(CLOCK_SLOW_TICK_MS);
    expect(tickMsFor(readoutAt(edge + 1), 1_000)).toBe(CLOCK_FAST_TICK_MS);
    const prompt = readoutAt(edge + 1, { promptHolder: "p2", frame: frame({ promptDeadline: NOW + 100 * MS_PER_SECOND }) });
    expect(tickMsFor(prompt, null)).toBe(CLOCK_FAST_TICK_MS);
  });

  it("R268 answered mulligan ticks slow, unanswered stays fast", () => {
    const far = NOW + 100 * MS_PER_SECOND;
    const mulligan = readClock(props({ mulligan: true, frame: frame({ promptDeadline: far }) }), 0);
    expect(mulligan.prompt?.kind).toBe("mulligan");
    expect(tickMsFor(mulligan, null)).toBe(CLOCK_FAST_TICK_MS);
    expect(tickMsFor(mulligan, null, false)).toBe(CLOCK_FAST_TICK_MS);
    expect(tickMsFor(mulligan, null, true)).toBe(CLOCK_SLOW_TICK_MS);
    // A real prompt, the fuse and the turn lead-in stay fast even when answered is somehow true.
    const prompt = readoutAt(edge + 1, { promptHolder: "p2", frame: frame({ promptDeadline: far }) });
    expect(tickMsFor(prompt, null, true)).toBe(CLOCK_FAST_TICK_MS);
    expect(tickMsFor(mulligan, 1_000, true)).toBe(CLOCK_FAST_TICK_MS);
    expect(tickMsFor(readoutAt(TURN_CLOCK_FINAL_MS, { mulligan: false }), null, true)).toBe(CLOCK_FAST_TICK_MS);
  });

  it("R268 answered mulligan renders once a second", () => {
    const far = NOW + 100 * MS_PER_SECOND;
    expect(commitsOver(props({ mulligan: true, frame: frame({ promptDeadline: far }) }), WINDOW_MS)).toBe(FAST_RENDERS);
    cleanup();
    expect(
      commitsOver(props({ mulligan: true, mulliganAnswered: true, frame: frame({ promptDeadline: far }) }), WINDOW_MS),
    ).toBe(SLOW_RENDERS);
  });
});
