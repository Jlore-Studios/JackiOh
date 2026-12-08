// R6125000: the rope buzz, once as the viewer's own turn clock enters its last seconds.

import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CLOCK_ALARM_SHARP_FROM_MS } from "../audio/constants.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { REDUCED_MOTION_QUERY } from "../settings/motion.ts";
import { setReducedMotion } from "../test/setup.ts";
import { HAPTIC_MIN_GAP_MS, HAPTIC_PATTERNS, resetSharedHapticsForTests } from "./haptics.ts";
import { ROPE_IDLE, planRopeBuzz, useRopeBuzz, type RopeMemory } from "./ropeBuzz.ts";
import { resetHapticsSettingsForTests, writeHapticsSettings } from "./settings.ts";

const SHARP = CLOCK_ALARM_SHARP_FROM_MS;

beforeEach(() => {
  localStorage.clear();
  resetHapticsSettingsForTests();
  resetSharedHapticsForTests();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  setReducedMotion(false);
  Reflect.deleteProperty(navigator, "vibrate");
});

function walk(readings: readonly number[], own = true): boolean[] {
  let memory: RopeMemory = ROPE_IDLE;
  return readings.map((remainingMs) => {
    const plan = planRopeBuzz(memory, { remainingMs, own });
    memory = plan.memory;
    return plan.buzz;
  });
}

describe("R6125000 the rope buzz planner", () => {
  it("R6125000 buzzes once at the crossing: 10_500 ms is silent, then SHARP_FROM_MS buzzes, then SHARP_FROM_MS - 200 and 3_000 are silent", () => {
    expect(walk([SHARP + 500, SHARP, SHARP - 200, 3_000])).toEqual([false, true, false, false]);
  });

  it("R6125000 a first reading already inside the last seconds buzzes once, and 0 ms or less never buzzes", () => {
    expect(walk([4_000, 3_800])).toEqual([true, false]);
    expect(walk([0, -50])).toEqual([false, false]);
    expect(walk([2_000, 0])).toEqual([true, false]);
  });

  it("R6125000 the opponent's clock, a null remaining and an unparsable one never buzz and reset the memory", () => {
    expect(walk([5_000, 3_000], false)).toEqual([false, false]);
    const spent: RopeMemory = { buzzed: true };
    expect(planRopeBuzz(spent, { remainingMs: 5_000, own: false })).toEqual({ memory: ROPE_IDLE, buzz: false });
    expect(planRopeBuzz(spent, { remainingMs: null, own: true })).toEqual({ memory: ROPE_IDLE, buzz: false });
    expect(planRopeBuzz(spent, { remainingMs: Number.NaN, own: true })).toEqual({ memory: ROPE_IDLE, buzz: false });
  });

  it("R6125000 a clock that moves back above the threshold, or an own clock that stops being own, arms it again", () => {
    let memory: RopeMemory = ROPE_IDLE;
    for (const step of [
      { remainingMs: 5_000, own: true, buzz: true },
      { remainingMs: SHARP + 1, own: true, buzz: false },
      { remainingMs: 5_000, own: true, buzz: true },
      { remainingMs: 4_000, own: false, buzz: false },
      { remainingMs: 3_000, own: true, buzz: true },
    ]) {
      const plan = planRopeBuzz(memory, { remainingMs: step.remainingMs, own: step.own });
      memory = plan.memory;
      expect(plan.buzz).toBe(step.buzz);
    }
  });
});

describe("R6125000 the rope buzz hook", () => {
  type Props = { ms: number | null; own: boolean };
  const run = (initialProps: Props) =>
    renderHook(
      ({ ms, own }: Props) => {
        useRopeBuzz(ms, own);
      },
      { initialProps },
    );

  function device(options: { touch?: boolean } = {}): ReturnType<typeof vi.fn> {
    const vibrate = vi.fn((_pattern: number[]) => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    const touch = options.touch ?? true;
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query) =>
        ({
          matches: (touch && query === COARSE_POINTER_QUERY) || (query === REDUCED_MOTION_QUERY && reducedFlag),
          media: query,
        }) as MediaQueryList,
    );
    return vibrate;
  }
  let reducedFlag = false;
  beforeEach(() => {
    reducedFlag = false;
  });

  it("R6125000 an own clock crossing into the last seconds buzzes HAPTIC_PATTERNS.rope exactly once across repaints and re-renders", () => {
    const vibrate = device();
    const view = run({ ms: 12_000, own: true });
    for (const ms of [9_800, 9_600, 5_000, 5_000]) view.rerender({ ms, own: true });
    expect(vibrate.mock.calls).toEqual([[[...HAPTIC_PATTERNS.rope]]]);
  });

  it("R6125000 the opponent's clock buzzes nothing", () => {
    const vibrate = device();
    const view = run({ ms: 12_000, own: false });
    for (const ms of [9_800, 5_000, 1_000]) view.rerender({ ms, own: false });
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("R6125000 nothing buzzes with the Vibration switch off, under reduced motion or without a touch pointer", () => {
    let vibrate = device();
    writeHapticsSettings({ vibration: false });
    run({ ms: 5_000, own: true });
    expect(vibrate).not.toHaveBeenCalled();

    writeHapticsSettings({ vibration: true });
    reducedFlag = true;
    run({ ms: 5_000, own: true });
    expect(vibrate).not.toHaveBeenCalled();

    reducedFlag = false;
    vi.restoreAllMocks();
    resetSharedHapticsForTests();
    vibrate = device({ touch: false });
    run({ ms: 5_000, own: true });
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("R6125000 a new turn buzzes again", () => {
    vi.useFakeTimers();
    const vibrate = device();
    const view = run({ ms: 9_000, own: true });
    expect(vibrate).toHaveBeenCalledTimes(1);
    view.rerender({ ms: 20_000, own: false });
    vi.advanceTimersByTime(HAPTIC_MIN_GAP_MS * 2);
    view.rerender({ ms: 9_000, own: true });
    expect(vibrate).toHaveBeenCalledTimes(2);
  });
});
