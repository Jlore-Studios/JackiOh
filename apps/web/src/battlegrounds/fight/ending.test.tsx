// R10353000: a fight whose time is over still ends on its result, whatever became of what flies over it.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../../game/contract.ts";
import * as clientErrors from "../../net/clientErrors.ts";
import BattlegroundsScreen from "../BattlegroundsScreen.tsx";
import { FINALE_LEAST_MS, FINALE_READ_MS } from "../config.ts";
import { bgConstants } from "../content.ts";
import { BattlegroundsContext } from "../store.ts";
import { everyFight, fightFrom, fightWhere, playedLobby, seenBy, testStore, type TestStore, type Watched } from "../test/fixtures.ts";
import { bgTestid } from "../testids.ts";

/** Played as the file loads, for all of its tests. */
playedLobby();

/** As a browser takes a motion: a number that is none is refused, and a time below none too. */
const animate = vi.fn(function (this: Element, frames: Keyframe[], { duration, delay = 0 }: KeyframeAnimationOptions) {
  const numbers = [Number(duration), delay, ...frames.flatMap(({ offset }) => (offset === undefined ? [] : [Number(offset)]))];
  if (numbers.some((one) => !Number.isFinite(one)) || Number(duration) < 0) throw new TypeError("The provided double value is non-finite.");
  return { finished: new Promise<void>(() => undefined) } as unknown as Animation;
});

const wall = { units: [{ card: "core-008", lane: 1, stats: { attack: 5, health: 5 } }] };
const ENDINGS: Readonly<Record<string, () => Watched>> = {
  hit: () => fightWhere(({ parts }) => (parts?.left?.health ?? 0) > 0 && parts?.left?.health !== bgConstants().heroHealth),
  out: () => fightWhere(({ parts }) => parts?.left !== undefined && parts.left.health <= 0),
  tie: () => ({ view: everyFight()[0]?.view ?? seenBy(playedLobby().over, 0), fight: fightFrom({ seed: "even", p1: wall, p2: wall }) }),
  ghost: () => fightWhere(({ foe, parts, result }) => foe.ghost && parts !== undefined && result.winner !== "draw"),
};

const TICK_MS = 50;

const at = (testId: string): HTMLElement => screen.getByTestId(testId);
const wait = (ms: number): void => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};
/** A step at a time, since each is set as the one before it is drawn. */
const pass = (ms: number): void => {
  for (let gone = 0; gone < ms; gone += TICK_MS) wait(TICK_MS);
};
const step = (): number => Number(at(bgTestid.battle).dataset["step"]);
const flown = (): Element[] => (animate.mock.contexts as Element[]).filter((what) => what.closest(".bg-finale") !== null);

function show({ view, fight }: Watched): TestStore {
  const store = testStore(view, fight);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

/** To the end of the board's last step, with `left` ms for its damage. */
function endWith(watched: Watched, left: number): void {
  // The board ticks from the monotonic clock, so the wall clock is left alone.
  const began = performance.now();
  show(watched);
  const last = Number(at(bgTestid.battle).dataset["steps"]) - 1;
  while (step() < last) wait(TICK_MS);
  animate.mockClear();
  const clock = vi.spyOn(performance, "now").mockReturnValue(began + bgConstants().combatSecondsMax * 1000 - FINALE_READ_MS - left);
  while (step() === last) wait(TICK_MS);
  clock.mockRestore();
}

/** The fight's result on its own board, and the way on. */
function expectResult({ fight }: Watched): void {
  expect(at(bgTestid.battle).dataset["stage"]).toBe("told");
  expect(at(bgTestid.fight)).toBeInTheDocument();
  expect(at(bgTestid.next)).toHaveFocus();
  const left = fight.parts?.left;
  if (left === undefined) return;
  expect(at(bgTestid.damage).textContent).toBe(String(fight.damage));
  expect(at(bgTestid.sum).querySelectorAll("[data-shown]")).toHaveLength(1 + (fight.parts?.survivors.length ?? 0));
  const loser = fight.result.winner === fight.side ? "opponent" : "you";
  expect(at(testid.hero(loser)).querySelector(".hero-health")?.textContent).toBe(String(Math.max(0, left.health)));
}

beforeEach(() => {
  vi.useFakeTimers();
  animate.mockClear();
  Element.prototype.animate = animate as unknown as typeof Element.prototype.animate;
  Object.defineProperty(document, "timeline", { configurable: true, value: { currentTime: 0 } });
});

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Element.prototype, "animate");
  Reflect.deleteProperty(document, "timeline");
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("R10353000 a fight whose time is over", () => {
  it.each(Object.keys(ENDINGS).flatMap((ending) => [-30_000, 0, 5].map((left) => [ending, left] as const)))(
    "R10353000 ends on its result at once, with nothing flying: a %s with %i ms left",
    (ending, left) => {
      const watched = ENDINGS[ending]?.() as Watched;
      const report = vi.spyOn(clientErrors, "reportClientError").mockImplementation(() => undefined);
      endWith(watched, left);
      expect(at(bgTestid.battle).querySelector(".bg-finale")?.getAttribute("data-ending")).toBe(ending);
      expectResult(watched);
      expect(flown()).toEqual([]);
      expect(report).not.toHaveBeenCalled();
    },
  );

  it.each(["hit", "out"])("R10353000 flies, with every number whole, in the least time it is given: a %s", (ending) => {
    const watched = ENDINGS[ending]?.() as Watched;
    endWith(watched, FINALE_LEAST_MS);
    pass(FINALE_LEAST_MS);
    expectResult(watched);
    expect(flown().length).toBeGreaterThan(0);
    expect(animate.mock.results.map(({ type }) => type)).not.toContain("throw");
  });

  it.each(Object.keys(ENDINGS))("R10353000 a page that stood still through all of it comes back to its result: a %s", (ending) => {
    const watched = ENDINGS[ending]?.() as Watched;
    const store = show(watched);
    wait(100);
    // Its timers stood still while the monotonic clock ran on: jump it forward without firing them.
    const now = performance.now();
    const clock = vi.spyOn(performance, "now").mockReturnValue(now + 10 * 60_000);
    pass(5000);
    expectResult(watched);
    expect(store.nexts()).toBe(0);
    clock.mockRestore();
  });

  it("R10353000 a page that stood still until the host had gone on comes back to where the lobby is", () => {
    const { combats, over } = playedLobby();
    const [now, next] = [combats[0], combats[1]];
    if (now === undefined || next === undefined) throw new Error("a lobby of one round");
    for (const [view, there] of [
      [{ ...seenBy(next, 0), phase: "shop" as const }, bgTestid.shop],
      [seenBy(over, 0), bgTestid.places],
    ] as const) {
      const watched = everyFight()[0];
      if (watched === undefined) throw new Error("no fight");
      const store = show(watched);
      wait(100);
      vi.setSystemTime(Date.now() + 60_000);
      act(() => {
        store.set({ view, fight: null, deadline: null });
      });
      pass(1000);
      expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
      expect(at(there)).toBeInTheDocument();
      cleanup();
    }
  });

  it("R10353000 a motion the browser refuses is reported, and takes no screen with it", () => {
    const report = vi.spyOn(clientErrors, "reportClientError").mockImplementation(() => undefined);
    animate.mockImplementation(() => {
      throw new TypeError("no");
    });
    const watched = ENDINGS["hit"]?.() as Watched;
    show(watched);
    pass(bgConstants().combatSecondsMax * 1000);
    expectResult(watched);
    expect(flown().length).toBeGreaterThan(0);
    expect(report).toHaveBeenCalled();
    expect(document.querySelector(".bg-finale__sky")?.childElementCount).toBe(0);
    animate.mockReset();
  });

  it("R10353000 no motion of the mode starts any other way", () => {
    const files = import.meta.glob<string>("../**/*.{ts,tsx}", { eager: true, query: "?raw", import: "default" });
    const own = Object.entries(files).filter(([path, text]) => !path.includes(".test.") && text.includes(".animate("));
    expect(own.map(([path]) => path)).toEqual(["../moving.ts"]);
  });
});
