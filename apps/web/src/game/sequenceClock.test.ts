// R1563006: the prompt's sequence clock (Meditative+ #20 KY's Competition) counts each sequence from
// when this client first saw its first question, and forgets the sequence once no question of it is
// open, as the host's clock does (`MatchClock::sync_sequence`).

import { Profiler, createElement, type ReactNode } from "react";
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { KY_COMPETITION_SECONDS } from "@jackioh/engine/config";

import { resetVisibility, setVisibility } from "../test/setup.ts";
import { SEQUENCE_WINDOW_MS, closeSequence, sequenceStartedAt, useSequenceSecondsLeft } from "./sequenceClock.ts";

beforeEach(() => {
  closeSequence();
});

afterEach(() => {
  resetVisibility();
  vi.useRealTimers();
});

const T = 1_700_000_000_000;

/** The `useSequenceSecondsLeft` formula, from a window's start: the whole seconds it has left. */
function secondsLeft(started: number, now: number): number {
  return Math.max(0, Math.ceil((started + SEQUENCE_WINDOW_MS - now) / 1000));
}

describe("the prompt's sequence clock (R1563006)", () => {
  it("R1563006 a closed sequence is forgotten, so a later first question with the same id starts a fresh window", () => {
    expect(sequenceStartedAt("q1", 0, T)).toBe(T);
    closeSequence();
    const restarted = sequenceStartedAt("q1", 0, T + 300_000);
    expect(restarted).toBe(T + 300_000);
    expect(secondsLeft(restarted, T + 300_000)).toBe(KY_COMPETITION_SECONDS);
  });

  it("R1563006 a question first met mid-sequence with no window open begins a fresh one", () => {
    expect(sequenceStartedAt("q7", 3, T)).toBe(T);
    expect(secondsLeft(T, T)).toBe(KY_COMPETITION_SECONDS);
  });

  it("R1563006 the second question of one sequence keeps the first question's window", () => {
    expect(sequenceStartedAt("q1", 0, T)).toBe(T);
    expect(sequenceStartedAt("q2", 1, T + 10_000)).toBe(T);
  });

  it("R6516000 a hidden tab freezes the sequence readout and shows the caught-up seconds, without moving the window start", () => {
    vi.useFakeTimers({ now: T });
    const { result } = renderHook(() => useSequenceSecondsLeft("q1", 0));
    expect(result.current).toBe(KY_COMPETITION_SECONDS);
    act(() => {
      vi.advanceTimersByTime(3_000);
    });
    expect(result.current).toBe(KY_COMPETITION_SECONDS - 3);
    act(() => {
      setVisibility("hidden");
      vi.advanceTimersByTime(10_000);
    });
    expect(result.current).toBe(KY_COMPETITION_SECONDS - 3);
    act(() => {
      setVisibility("visible");
    });
    expect(result.current).toBe(KY_COMPETITION_SECONDS - 13);
    expect(sequenceStartedAt("q1", 0, T + 99_000)).toBe(T);
  });

  it("the sequence readout repaints once a second", () => {
    vi.useFakeTimers({ now: T });
    let commits = 0;
    function Wrapper({ children }: { children: ReactNode }) {
      return createElement(Profiler, { id: "sequence-clock", onRender: () => (commits += 1) }, children);
    }
    renderHook(() => useSequenceSecondsLeft("q1", 0), { wrapper: Wrapper });
    const settled = commits;
    // Finer than the pace, so no two ticks share a step.
    for (let spent = 0; spent < 10_000; spent += 250) {
      act(() => {
        vi.advanceTimersByTime(250);
      });
    }
    expect(commits - settled).toBe(10);
    expect(commits - settled).toBeLessThanOrEqual(10);
  });

  it("each repaint shows the whole seconds left at that moment", () => {
    vi.useFakeTimers({ now: T });
    const { result } = renderHook(() => useSequenceSecondsLeft("q1", 0));
    expect(result.current).toBe(KY_COMPETITION_SECONDS);
    for (let step = 0; step < 5; step += 1) {
      act(() => {
        vi.advanceTimersByTime(1_000);
      });
      expect(result.current).toBe(KY_COMPETITION_SECONDS - 1 - step);
    }
  });

  it("R6516000 a question first seen in a hidden tab starts its window then, not at the frozen readout's time", () => {
    vi.useFakeTimers({ now: T });
    const { result, rerender } = renderHook(({ id, streak }) => useSequenceSecondsLeft(id, streak), {
      initialProps: { id: undefined as string | undefined, streak: undefined as number | undefined },
    });
    expect(result.current).toBeNull();
    act(() => {
      setVisibility("hidden");
      vi.advanceTimersByTime(20_000);
    });
    rerender({ id: "q1", streak: 0 });
    expect(sequenceStartedAt("q1", 0, 0)).toBe(T + 20_000);
    expect(result.current).toBe(KY_COMPETITION_SECONDS);
  });
});
