// #9823: the Rush clock warns like the match clock in its last 30 seconds (R439, R506), with one
// buzz per run (R6125000). The queue counts up with no deadline, so QueueBanner stays silent.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "../audio/settings.ts";
import type { AudioEngine } from "../audio/types.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { HAPTIC_PATTERNS, resetSharedHapticsForTests, HAPTIC_MIN_GAP_MS } from "../haptics/haptics.ts";
import { resetHapticsSettingsForTests } from "../haptics/settings.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { queueClock } from "../shell/QueueBanner.tsx";
import { setReducedMotion } from "../test/setup.ts";
import { RushClock } from "./RushClock.tsx";
import { puzzlesTestid } from "./testids.ts";

const NOW = 1_700_000_000_000;

function recordingEngine(): AudioEngine & { beats: [string, number | undefined, number | undefined][] } {
  const beats: [string, number | undefined, number | undefined][] = [];
  const fake = {
    beats,
    state: () => "running" as const,
    playSfx: (id: string, params?: { amount?: number }, delayMs?: number) => {
      beats.push([id, params?.amount, delayMs]);
      return true;
    },
  };
  return fake as unknown as AudioEngine & { beats: [string, number | undefined, number | undefined][] };
}

/** A touch device with vibration, so the buzz can land. */
function device(): ReturnType<typeof vi.fn<(pattern: number[]) => boolean>> {
  const vibrate = vi.fn((_pattern: number[]) => true);
  Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
  vi.spyOn(window, "matchMedia").mockImplementation((q) => ({ matches: q === COARSE_POINTER_QUERY, media: q }) as MediaQueryList);
  return vibrate;
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  localStorage.clear();
  resetAudioSettingsForTests();
  resetHapticsSettingsForTests();
  resetSharedHapticsForTests();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  setAudioEngineForTests(null);
  localStorage.clear();
  resetAudioSettingsForTests();
  resetHapticsSettingsForTests();
  resetSharedHapticsForTests();
  resetLocaleForTests();
  setReducedMotion(false);
  Reflect.deleteProperty(navigator, "vibrate");
});

describe("R506 the Rush's last 30 s warn like a turn clock's", () => {
  it("R506 a countdown through the last 30 s beats twenty heartbeats, then ten ticks sharper every second", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    const view = render(<RushClock deadline={NOW + 35_500} skew={0} />);
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toHaveTextContent("0:36");
    for (let ms = 35_250; ms >= 0; ms -= 250) {
      view.rerender(<RushClock deadline={NOW + ms} skew={0} />);
    }
    expect(engine.beats).toHaveLength(30);
    expect(engine.beats.slice(0, 20).map(([id]) => id)).toEqual(Array(20).fill("heartbeat"));
    expect(engine.beats.slice(20).map(([id]) => id)).toEqual(Array(10).fill("clockTick"));
    expect(engine.beats.slice(20).map(([, amount]) => amount)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(screen.getByTestId(puzzlesTestid.rushClock).dataset["urgent"]).toBe("true");
  });

  it("R506 a muted Rush run stays silent across the whole window", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    writeAudioSettings({ muted: true });
    const view = render(<RushClock deadline={NOW + 35_500} skew={0} />);
    for (let ms = 35_250; ms >= 0; ms -= 250) {
      view.rerender(<RushClock deadline={NOW + ms} skew={0} />);
    }
    expect(engine.beats).toEqual([]);
  });

  it("R506 leaving the run cuts its beat: unmounting stops what a mounted clock keeps scheduling", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    const view = render(<RushClock deadline={NOW + 28_000} skew={0} />);
    expect(engine.beats).toEqual([["heartbeat", undefined, 0]]);
    vi.setSystemTime(NOW + 1_000);
    act(() => {
      vi.advanceTimersByTime(1_000);
    });
    expect(engine.beats.length).toBeGreaterThan(1);
    const scheduled = engine.beats.length;
    view.unmount();
    vi.setSystemTime(NOW + 6_000);
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(engine.beats).toHaveLength(scheduled);
  });
});

describe("R6125000 the Rush buzz fires at most once per run", () => {
  it("R6125000 crossing into the last 10 s buzzes once, and a new run buzzes again", () => {
    const vibrate = device();
    const view = render(<RushClock deadline={NOW + 12_000} skew={0} />);
    for (const ms of [9_800, 9_600, 5_000, 5_000, 1_000]) view.rerender(<RushClock deadline={NOW + ms} skew={0} />);
    expect(vibrate).toHaveBeenCalledTimes(1);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);

    // The run ends and a new one mounts: its memory is fresh, and time has passed the haptic gap.
    view.unmount();
    act(() => {
      vi.advanceTimersByTime(HAPTIC_MIN_GAP_MS * 2);
    });
    const next = render(<RushClock deadline={Date.now() + 9_000} skew={0} />);
    expect(vibrate).toHaveBeenCalledTimes(2);
    next.unmount();
  });
});

describe("audit the queue counts up with no deadline", () => {
  it("audit queueClock floors elapsed seconds upward, from an elapsed time only", () => {
    expect(queueClock(0)).toBe("0:00");
    expect(queueClock(1_999)).toBe("0:01");
    expect(queueClock(61_000)).toBe("1:01");
  });

  it("audit QueueBanner wires no alarm, no haptics and no deadline", () => {
    const src = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../shell/QueueBanner.tsx"), "utf8");
    expect(src).not.toContain("useTurnClockAlarm");
    expect(src).not.toContain("useRopeBuzz");
    expect(src).not.toContain("playSfx");
    expect(src).not.toContain("deadline");
  });
});
