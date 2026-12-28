// #9823: the shop clock warns like the match clock in its last seconds (R439, R506), with one
// buzz per phase (R6125000). The watcher stays silent: a watcher loses nothing, so WatchClock
// wires no alarm and no haptics.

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
import { setReducedMotion } from "../test/setup.ts";
import { watchClockOf, WatchClock } from "../together/WatchClock.tsx";
import { watchTestid } from "../together/testids.ts";
import { ShopClock } from "./ShopClock.tsx";
import { bgTestid } from "./testids.ts";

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

describe("R506 the shop's last 10 s schedule the same beats as a turn clock's last 10 s", () => {
  it("R506 a 10-second shop countdown ticks ten times, sharper every second, then stops at 0", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    const view = render(<ShopClock deadline={NOW + 10_500} />);
    expect(screen.getByTestId(bgTestid.clock)).toHaveTextContent("11");
    for (let ms = 10_250; ms >= 0; ms -= 250) {
      view.rerender(<ShopClock deadline={NOW + ms} />);
    }
    expect(engine.beats.map(([id]) => id)).toEqual(Array(10).fill("clockTick"));
    expect(engine.beats.map(([, amount]) => amount)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(engine.beats.map(([, , delay]) => delay)).toEqual(Array(10).fill(250));
    expect(screen.getByTestId(bgTestid.clock).dataset["urgent"]).toBe("true");
  });

  it("R506 the shop stays silent when the player's sound is off, and with no deadline", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    writeAudioSettings({ muted: true });
    const view = render(<ShopClock deadline={NOW + 10_500} />);
    for (let ms = 10_250; ms >= 0; ms -= 250) {
      view.rerender(<ShopClock deadline={NOW + ms} />);
    }
    expect(engine.beats).toEqual([]);

    view.unmount();
    const silent = render(<ShopClock deadline={null} />);
    expect(silent.queryByTestId(bgTestid.clock)).toBeNull();
    expect(engine.beats).toEqual([]);
  });

  it("R506 leaving the shop cuts its beat: unmounting stops what a mounted clock keeps scheduling", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    const view = render(<ShopClock deadline={NOW + 8_000} />);
    expect(engine.beats).toEqual([["clockTick", 3, 0]]);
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

describe("R6125000 the shop buzz fires at most once per phase", () => {
  it("R6125000 crossing into the last 10 s buzzes once, and a new phase buzzes again", () => {
    const vibrate = device();
    const view = render(<ShopClock deadline={NOW + 10_500} />);
    view.rerender(<ShopClock deadline={NOW + 9_800} />);
    expect(vibrate).toHaveBeenCalledTimes(1);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.rope]);
    for (const ms of [9_600, 5_000, 5_000, 1_000]) view.rerender(<ShopClock deadline={NOW + ms} />);
    expect(vibrate).toHaveBeenCalledTimes(1);

    // The phase ends: a null deadline resets the memory, and time passes before the next phase.
    view.rerender(<ShopClock deadline={null} />);
    act(() => {
      vi.advanceTimersByTime(HAPTIC_MIN_GAP_MS * 2);
    });
    view.rerender(<ShopClock deadline={Date.now() + 9_000} />);
    expect(vibrate).toHaveBeenCalledTimes(2);
  });
});

describe("audit the watcher stays silent", () => {
  it("audit WatchClock renders across its countdown with no playSfx call", () => {
    const engine = recordingEngine();
    setAudioEngineForTests(engine);
    const view = render(<WatchClock reading={watchClockOf(12_000)} />);
    expect(screen.getByTestId(watchTestid.clock)).toBeInTheDocument();
    vi.setSystemTime(NOW + 5_000);
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(engine.beats).toEqual([]);
    view.unmount();
  });

  it("audit WatchClock wires no alarm and no haptics", () => {
    const src = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../together/WatchClock.tsx"), "utf8");
    expect(src).not.toMatch(/from ["']\.\.\/(audio|haptics)\//);
    expect(src).not.toContain("useTurnClockAlarm(");
    expect(src).not.toContain("useRopeBuzz(");
  });
});
