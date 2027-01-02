// #9823: a clock that is only a deadline warns as the match clock does (R439, R506, R6125000), in a hidden tab too.

import { Profiler } from "react";
import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { writeAudioSettings } from "../audio/settings.ts";
import { HAPTIC_PATTERNS } from "../haptics/haptics.ts";
import { writeHapticsSettings } from "../haptics/settings.ts";
import { pass, TEN_TICKS, watchAlarm, type AlarmWatch } from "../test/deadlineAlarm.ts";
import { setVisibility } from "../test/setup.ts";
import { MS_PER_SECOND, TURN_CLOCK_FINAL_MS, TURN_CLOCK_LAST_MS } from "./clockConstants.ts";
import { DeadlineAlarm } from "./DeadlineAlarm.tsx";

const HEARTBEATS: readonly string[] = Array.from({ length: 20 }, () => "heartbeat");

let alarm: AlarmWatch;

beforeEach(() => {
  vi.useFakeTimers();
  alarm = watchAlarm();
});

afterEach(() => {
  cleanup();
  alarm.restore();
  vi.useRealTimers();
});

describe("DeadlineAlarm", () => {
  it("R506 beats once for each of the last 30 seconds, a heartbeat and then ten sharper ticks", async () => {
    render(<DeadlineAlarm until={performance.now() + 32_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(1_500);
    expect(alarm.beats()).toEqual([]);
    await pass(32_000);
    expect(alarm.beats()).toEqual([...HEARTBEATS, ...TEN_TICKS]);
  });

  it("the alarm driver repaints once a second outside its warning, where no beat is scheduled", async () => {
    let commits = 0;
    render(
      <Profiler id="deadline-alarm" onRender={() => (commits += 1)}>
        <DeadlineAlarm until={performance.now() + 62_000} from={TURN_CLOCK_FINAL_MS} />
      </Profiler>,
    );
    const settled = commits;
    // Finer than the pace, so no two ticks share a step.
    await pass(10_000, 250);
    expect(commits - settled).toBeLessThanOrEqual(10);
    expect(alarm.beats()).toEqual([]);
  });

  it("R506 plans every beat in a hidden tab, whose timers run once a second", async () => {
    setVisibility("hidden");
    render(<DeadlineAlarm until={performance.now() + 32_300} from={TURN_CLOCK_FINAL_MS} />);
    await pass(33_000, MS_PER_SECOND);
    expect(alarm.beats()).toEqual([...HEARTBEATS, ...TEN_TICKS]);
  });

  it.each([
    ["shown", "visible", 250],
    ["hidden", "hidden", MS_PER_SECOND],
  ] as const)("R506 with a 10 second window sounds the ten ticks and no heartbeat, in a %s tab", async (_what, visibility, everyMs) => {
    // Every place the ticks of its interval can fall in the second.
    for (const offset of [0, 100, 249, 300, 500, 900]) {
      const before = alarm.beats().length;
      setVisibility(visibility);
      const { unmount } = render(<DeadlineAlarm until={performance.now() + 32_000 + offset} from={TURN_CLOCK_LAST_MS} />);
      await pass(33_000, everyMs);
      expect(alarm.beats().slice(before), String(offset)).toEqual(TEN_TICKS);
      unmount();
    }
  });

  it("R506 is silent while the player's sound is off, and still buzzes", async () => {
    writeAudioSettings({ muted: true });
    render(<DeadlineAlarm until={performance.now() + 12_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(12_000);
    expect(alarm.beats()).toEqual([]);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });

  it("R6125000 buzzes once, at 10 seconds left, and never with Vibration off", async () => {
    const { unmount } = render(<DeadlineAlarm until={performance.now() + 12_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(1_750);
    expect(alarm.vibrate).not.toHaveBeenCalled();
    await pass(11_000);
    expect(alarm.vibrate.mock.calls).toEqual([[[...HAPTIC_PATTERNS.rope]]]);
    unmount();
    writeHapticsSettings({ vibration: false });
    render(<DeadlineAlarm until={performance.now() + 12_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(12_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });

  it("R6125000 a deadline told again a little later neither buzzes nor beats twice", async () => {
    const until = performance.now() + 10_500;
    const { rerender } = render(<DeadlineAlarm until={until} from={TURN_CLOCK_FINAL_MS} />);
    await pass(1_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    rerender(<DeadlineAlarm until={until + 1_500} from={TURN_CLOCK_FINAL_MS} />);
    await pass(12_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    expect(alarm.beats()).toEqual(TEN_TICKS);
  });

  it("R6125000 a clock that never starts again buzzes once however late an answer tells its deadline", async () => {
    const until = performance.now() + 10_500;
    const { rerender } = render(<DeadlineAlarm until={until} from={TURN_CLOCK_FINAL_MS} />);
    await pass(1_000);
    rerender(<DeadlineAlarm until={until + 8_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(19_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    expect(alarm.beats()).toEqual(TEN_TICKS);
  });

  it("R5633000 leaving cuts the beats already booked and plans no more", async () => {
    const { unmount } = render(<DeadlineAlarm until={performance.now() + 8_000} from={TURN_CLOCK_FINAL_MS} />);
    await pass(2_000);
    const before = alarm.beats().length;
    expect(before).toBeGreaterThan(0);
    const [scope, ...others] = alarm.sounded();
    expect(others).toEqual([]);
    expect(scope?.close).not.toHaveBeenCalled();
    unmount();
    expect(scope?.close).toHaveBeenCalledTimes(1);
    await pass(6_000);
    expect(alarm.beats()).toHaveLength(before);
  });

  it("a wall-clock step adds no beat and skips none", async () => {
    let mono = 1_000_000;
    const { rerender } = render(<DeadlineAlarm until={mono + 12_000} from={TURN_CLOCK_FINAL_MS} monotonic={() => mono} />);
    await pass(2_000);
    const before = alarm.beats().length;
    expect(before).toBeGreaterThan(0);
    // The wall clock jumps forward a minute while the monotonic source stands still.
    const wall = Date.now();
    vi.setSystemTime(wall + 60_000);
    await pass(5_000);
    expect(alarm.beats()).toHaveLength(before);
    // And back again: still no added or skipped beat.
    vi.setSystemTime(wall - 60_000);
    await pass(5_000);
    expect(alarm.beats()).toHaveLength(before);
    // Time may still pass on the monotonic clock: the beats resume from where they were.
    rerender(<DeadlineAlarm until={mono + 12_000} from={TURN_CLOCK_FINAL_MS} monotonic={() => mono} />);
    mono += 5_000;
    await pass(5_000);
    expect(alarm.beats().length).toBeGreaterThan(before);
  });
});
