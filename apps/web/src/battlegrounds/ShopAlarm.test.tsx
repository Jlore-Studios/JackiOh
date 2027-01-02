// #9823: the shop's last seconds warn as a turn clock's do (R439, R506), with one buzz a phase (R6125000). A watcher
// loses nothing when time runs out, so the watcher's clock stays silent.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgView } from "@jackioh/run";

import { writeAudioSettings } from "../audio/settings.ts";
import { DEADLINE_ALARM_TICK_MS } from "../game/clockConstants.ts";
import { pass, TEN_TICKS, watchAlarm, type AlarmWatch } from "../test/deadlineAlarm.ts";
import { setVisibility } from "../test/setup.ts";
import { watchTestid } from "../together/testids.ts";
import { WatchClock, watchClockOf } from "../together/WatchClock.tsx";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { ShopAlarm } from "./ShopAlarm.tsx";
import { ShopClock } from "./ShopClock.tsx";
import { BattlegroundsContext } from "./store.ts";
import { shopView, testStore, type TestStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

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

/** The screen on `view`, its phase ending in `ms`. */
function show(view: BgView, ms: number): TestStore {
  const store = testStore(view);
  store.set({ deadline: performance.now() + ms });
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

const heroView = (): BgView => ({ ...shopView({ heroOffer: ["bg-hero-gary", "bg-hero-ky"] }), phase: "hero", round: 0, seats: shopView().seats.map(({ hero: _hero, ...seat }) => seat) });

describe("the shop clock's warning", () => {
  it("R506 ticks once for each of the shop's last 10 seconds, sharper every second, and not before", async () => {
    show(shopView(), 35_000);
    await pass(24_000);
    expect(screen.getByTestId(bgTestid.clock).dataset["urgent"]).toBeUndefined();
    expect(alarm.beats()).toEqual([]);
    await pass(11_500);
    expect(screen.getByTestId(bgTestid.clock).dataset["urgent"]).toBe("true");
    expect(alarm.beats()).toEqual(TEN_TICKS);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });

  it("R506 ticks in a hidden tab too", async () => {
    show(shopView(), 35_000);
    setVisibility("hidden");
    await pass(36_000, 1_000);
    expect(alarm.beats()).toEqual(TEN_TICKS);
  });

  it("R506 is silent when the player's sound is off, and with no deadline", async () => {
    writeAudioSettings({ muted: true });
    const store = show(shopView(), 10_500);
    await pass(5_000);
    writeAudioSettings({ muted: false });
    act(() => {
      store.set({ deadline: null });
    });
    await pass(5_000);
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
    expect(alarm.beats()).toEqual([]);
  });

  it("R6125000 buzzes once a shop, however the view changes, and again in the next round's", async () => {
    const view = shopView();
    const store = show(view, 10_500);
    await pass(2_000);
    act(() => {
      store.set({ view: { ...view, own: { ...view.own, gold: 0 } } });
    });
    await pass(3_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    act(() => {
      store.set({ view: { ...view, round: view.round + 1 }, deadline: performance.now() + 9_000 });
    });
    await pass(3_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(2);
  });

  it("R9256002 warns at the new end when a server that came back starts the phase's clock again", async () => {
    const store = show(shopView(), 15_000);
    await pass(2_000);
    act(() => {
      store.set({ deadline: performance.now() + 40_000 });
    });
    await pass(29_000);
    expect(alarm.beats()).toEqual([]);
    expect(alarm.vibrate).not.toHaveBeenCalled();
    await pass(11_500);
    expect(alarm.beats()).toEqual(TEN_TICKS);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });

  it("R9256002 warns again when the clock starts again after its warning", async () => {
    const store = show(shopView(), 10_500);
    await pass(11_000);
    act(() => {
      store.set({ deadline: performance.now() + 35_000 });
    });
    await pass(35_500);
    expect(alarm.beats()).toEqual([...TEN_TICKS, ...TEN_TICKS]);
    expect(alarm.vibrate).toHaveBeenCalledTimes(2);
  });

  it("R6125000 a deadline told again a second later, on a reconnect, warns once", async () => {
    const store = show(shopView(), 10_500);
    const { deadline } = store.table();
    await pass(1_000);
    act(() => {
      store.set({ deadline: (deadline ?? 0) + 1_000 });
    });
    await pass(11_000);
    expect(alarm.beats()).toEqual(TEN_TICKS);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });

  it("R268 warns in the hero pick until a hero is picked", async () => {
    const view = heroView();
    const store = show(view, 8_500);
    await pass(2_000);
    const before = alarm.beats().length;
    expect(before).toBeGreaterThan(0);
    act(() => {
      store.set({ view: { ...view, seats: view.seats.map((seat, index) => (index === view.seat ? { ...seat, hero: "bg-hero-gary" } : seat)) } });
    });
    await pass(7_000);
    expect(screen.getByTestId(bgTestid.clock)).toBeInTheDocument();
    expect(alarm.beats()).toHaveLength(before);
  });

  it("a wall-clock step moves neither the shop clock nor its alarm beats", async () => {
    let mono = 1_000_000;
    const monotonic = (): number => mono;
    // Inside the warning, so a beat is there to be moved: 8 s left is the third of the ten ticks.
    const deadline = mono + 8_000;
    render(
      <>
        <ShopClock deadline={deadline} monotonic={monotonic} />
        <ShopAlarm deadline={deadline} monotonic={monotonic} />
      </>,
    );
    await pass(2_000);
    const text = (): string | null => screen.getByTestId(bgTestid.clock).textContent;
    expect(text()).toBe("Time left 0:08");
    const before = alarm.beats();
    expect(before.length).toBeGreaterThan(0);
    const wall = Date.now();
    for (const step of [60_000, -60_000]) {
      act(() => {
        vi.setSystemTime(wall + step);
      });
      await pass(2_000);
      expect(text(), String(step)).toBe("Time left 0:08");
      expect(alarm.beats(), String(step)).toEqual(before);
    }
    for (let gone = 0; gone < 8_500; gone += DEADLINE_ALARM_TICK_MS) {
      mono += DEADLINE_ALARM_TICK_MS;
      await pass(DEADLINE_ALARM_TICK_MS);
    }
    expect(alarm.beats()).toEqual(TEN_TICKS.slice(2));
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
  });
});

describe("the audit of the other clocks", () => {
  it("the watcher's clock runs out in silence, since a watcher loses nothing", async () => {
    render(<WatchClock reading={watchClockOf(12_000)} />);
    await pass(12_000);
    expect(screen.getByTestId(watchTestid.clock)).toBeInTheDocument();
    expect(alarm.beats()).toEqual([]);
    expect(alarm.vibrate).not.toHaveBeenCalled();
  });
});
