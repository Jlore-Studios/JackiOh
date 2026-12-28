// What a deadline's alarm did (#9823), for the tests of the clocks that have one: the beats its scopes were sent and the
// phone's buzzes. The caller holds the fake timers.

import { act } from "@testing-library/react";
import { vi, type Mock } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { resetAudioSettingsForTests } from "../audio/settings.ts";
import { fakeAudioEngine, fakeScope } from "../audio/test/fakeAudio.ts";
import { COARSE_POINTER_QUERY } from "../breakpoints.ts";
import { DEADLINE_ALARM_TICK_MS } from "../game/clockConstants.ts";
import { resetSharedHapticsForTests } from "../haptics/haptics.ts";
import { resetHapticsSettingsForTests } from "../haptics/settings.ts";
import { resetVisibility } from "./setup.ts";

export type AlarmWatch = {
  /** Each beat as "heartbeat", or "clockTick 1" to "clockTick 10", in the order sent; only beats marked `alarm`. */
  beats: () => string[];
  /** The scopes that were sent a beat. */
  sounded: () => ReturnType<typeof fakeScope>[];
  vibrate: Mock<(pattern: number[]) => boolean>;
  restore: () => void;
};

export const TEN_TICKS: readonly string[] = Array.from({ length: 10 }, (_, index) => `clockTick ${String(index + 1)}`);

/** A touch device that vibrates, and an engine that records. */
export function watchAlarm(): AlarmWatch {
  resetAudioSettingsForTests();
  resetHapticsSettingsForTests();
  resetSharedHapticsForTests();
  const sent: { scope: ReturnType<typeof fakeScope>; beat: string }[] = [];
  const scope = (): ReturnType<typeof fakeScope> => {
    const made = fakeScope();
    made.playSfx.mockImplementation((id, params, _delayMs, options) => {
      if (options?.alarm === true) sent.push({ scope: made, beat: params?.amount === undefined ? id : `${id} ${String(params.amount)}` });
      return true;
    });
    return made;
  };
  setAudioEngineForTests(fakeAudioEngine({ scope: vi.fn(scope) }));
  const vibrate = vi.fn((_pattern: number[]) => true);
  Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
  const real = window.matchMedia.bind(window);
  const media = vi.spyOn(window, "matchMedia").mockImplementation((query) => (query === COARSE_POINTER_QUERY ? ({ matches: true, media: query } as MediaQueryList) : real(query)));
  return {
    beats: () => sent.map(({ beat }) => beat),
    sounded: () => [...new Set(sent.map((each) => each.scope))],
    vibrate,
    restore: () => {
      media.mockRestore();
      Reflect.deleteProperty(navigator, "vibrate");
      resetVisibility();
      setAudioEngineForTests(null);
      window.localStorage.clear();
      resetAudioSettingsForTests();
      resetHapticsSettingsForTests();
      resetSharedHapticsForTests();
    },
  };
}

/** Lets fake time pass a tick at a time, each drawn before the next. `everyMs`: a hidden tab's timers run once a second. */
export async function pass(ms: number, everyMs: number = DEADLINE_ALARM_TICK_MS): Promise<void> {
  for (let gone = 0; gone < ms; gone += everyMs) {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(Math.min(everyMs, ms - gone));
    });
  }
}
