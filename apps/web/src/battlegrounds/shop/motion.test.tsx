// The table's motion holds nothing up, and rests under Reduce Motion and on a hidden page.

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView } from "@jackioh/run";

import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import BattlegroundsScreen from "../BattlegroundsScreen.tsx";
import { BattlegroundsContext } from "../store.ts";
import { card, shopView, testStore, type TestStore } from "../test/fixtures.ts";
import { bgTestid } from "../testids.ts";
import { onShopEvent } from "./events.ts";

const animate = vi.fn(() => ({ finished: new Promise<void>(() => undefined) }) as unknown as Animation);
const wanted = card("bg-spikey-steven", { gold: 3 });
const units = [wanted];
const lanes = (own: BgCardView): (BgCardView | null)[] => [own, null, null, null, null];
const base = shopView();
const before = { ...base, own: { ...base.own, shop: { ...base.own.shop, units } } };
const bought = { ...before, own: { ...before.own, hand: [wanted], shop: { ...before.own.shop, units: [] } } };

function open(): TestStore {
  const store = testStore(before);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}
const flights = (): number => document.querySelectorAll(".bg-flight").length;

beforeEach(() => {
  animate.mockClear();
  Element.prototype.animate = animate as unknown as typeof Element.prototype.animate;
});
afterEach(() => {
  cleanup();
  Reflect.deleteProperty(Element.prototype, "animate");
  resetFxSettingsForTests();
  vi.restoreAllMocks();
});

describe("R9950000 the shop's motion", () => {
  it("R9950000 a card bought flies to the hand, which holds it at once", () => {
    const store = open();
    animate.mockClear();
    act(() => {
      store.set({ view: bought });
    });
    expect(flights()).toBe(1);
    // One card by its test id: the copy in flight is nobody's to press or to read.
    expect(screen.getByTestId(bgTestid.card(wanted.uid)).closest(".bg-hand")).not.toBeNull();
    expect(document.querySelector(".bg-stage")?.getAttribute("aria-hidden")).toBe("true");
    expect(document.querySelector(".bg-stage button")).toBeNull();
  });

  it("R9965003 a Unit eaten out of the shop flies to the one that ate it", () => {
    const store = open();
    const eater = card("bg-a-wee-whelp");
    const beside = { ...before, own: { ...before.own, board: lanes(eater) } };
    act(() => {
      store.set({ view: beside });
    });
    const [flown, heard] = [flights(), [] as unknown[]];
    const stop = onShopEvent((event) => heard.push(event));
    act(() => {
      store.set({ view: { ...beside, own: { ...beside.own, shop: { ...beside.own.shop, units: [] }, board: lanes({ ...eater, attack: 9, health: 9 }) } } });
    });
    stop();
    expect(heard).toEqual([{ type: "eat", card: wanted, by: eater.uid }]);
    expect(flights()).toBe(flown + 1);
  });

  it.each(["reduced motion", "a hidden page"])("R9950000 nothing moves under %s, and the event is told all the same", (why) => {
    if (why === "reduced motion") setFxSettings({ motion: "reduce" });
    else vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    const heard: string[] = [];
    const stop = onShopEvent(({ type }) => heard.push(type));
    const store = open();
    act(() => {
      store.set({ view: bought });
    });
    stop();
    expect(heard).toEqual(["open", "buy"]);
    expect(animate).not.toHaveBeenCalled();
    expect(flights()).toBe(0);
    expect(screen.getByTestId(bgTestid.card(wanted.uid)).closest(".bg-hand")).not.toBeNull();
  });

  it("R9974000 a rewind tells and plays nothing", () => {
    const store = open();
    act(() => {
      store.set({ view: bought });
    });
    const [flown, heard] = [flights(), [] as string[]];
    const stop = onShopEvent(({ type }) => heard.push(type));
    act(() => {
      store.set({ view: before, rewinds: 1 });
    });
    expect(heard, "a buy taken back is no sale").toEqual([]);
    expect(flights()).toBe(flown);
    expect(screen.getByTestId(bgTestid.card(wanted.uid)).closest(".bg-tavern")).not.toBeNull();
    act(() => {
      store.set({ view: bought });
    });
    stop();
    expect(heard).toEqual(["buy"]);
  });
});
