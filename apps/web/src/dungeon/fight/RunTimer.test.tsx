// B24 (DR14 part E, #2706): the run's timer on screen, the time the run was played (R3502000).

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetVisibility, setVisibility } from "../../test/setup.ts";
import { FIGHT_TIMER_TICK_MS } from "./config.ts";
import { formatElapsedTime } from "../elapsed.ts";
import { RunTimer } from "./RunTimer.tsx";
import { fightTestid } from "./testids.ts";

const T0 = Date.UTC(2026, 10, 1, 20, 0, 0);

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
});

describe("B24 the run's timer", () => {
  it("B24 formatElapsedTime writes whole seconds, M:SS below the hour and H:MM:SS past it", () => {
    expect(formatElapsedTime(0)).toBe("0:00");
    expect(formatElapsedTime(65_000)).toBe("1:05");
    expect(formatElapsedTime(65_999)).toBe("1:05");
    expect(formatElapsedTime(3_725_000)).toBe("1:02:05");
    expect(formatElapsedTime(3_723_000)).toBe("1:02:03");
    expect(formatElapsedTime(-5)).toBe("0:00");
  });

  it("B24 a timer shows the run's time on screen and goes on as it runs", () => {
    vi.useFakeTimers({ now: T0 });
    render(<RunTimer elapsedMs={65_000} resumedAt={T0} />);
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 1:05");
    act(() => {
      vi.advanceTimersByTime(3 * FIGHT_TIMER_TICK_MS);
    });
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 1:08");
  });

  it("R6516000 a hidden tab draws nothing and shows the caught-up run time", () => {
    vi.useFakeTimers({ now: T0 });
    render(<RunTimer elapsedMs={65_000} resumedAt={T0} />);
    act(() => {
      setVisibility("hidden");
      vi.advanceTimersByTime(5 * FIGHT_TIMER_TICK_MS);
    });
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 1:05");
    act(() => {
      setVisibility("visible");
    });
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 1:10");
  });

  it("B24 a run with no time kept reads 0:00", () => {
    vi.useFakeTimers({ now: T0 });
    render(<RunTimer elapsedMs={null} resumedAt={null} />);
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("0:00");
  });

  it("R3502000 after a reload the timer shows the kept total, then runs on", () => {
    vi.useFakeTimers({ now: T0 });
    render(<RunTimer elapsedMs={300_000} resumedAt={T0} />);
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 5:00");
    act(() => {
      vi.advanceTimersByTime(2 * FIGHT_TIMER_TICK_MS);
    });
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 5:02");
  });

  it("R3502000 a paused timer holds the kept total", () => {
    vi.useFakeTimers({ now: T0 });
    render(<RunTimer elapsedMs={125_000} resumedAt={null} />);
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 2:05");
    act(() => {
      vi.advanceTimersByTime(5 * FIGHT_TIMER_TICK_MS);
    });
    expect(screen.getByTestId(fightTestid.timer)).toHaveTextContent("Run time 2:05");
  });
});
