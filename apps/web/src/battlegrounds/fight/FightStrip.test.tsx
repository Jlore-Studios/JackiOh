// The fight strip's hero power reads like the shop's: its uses and rounds left beside it, a spent
// power unusable, and a tap that only inspects (#10298).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { BgView } from "@jackioh/run";

import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { BattlegroundsContext } from "../store.ts";
import { fightFrom, shopView, testStore } from "../test/fixtures.ts";
import { bgTestid } from "../testids.ts";
import { FightStrip } from "./FightStrip.tsx";

function strip(view: BgView) {
  const fight = fightFrom({
    seed: "strip",
    p1: { units: [{ card: "core-008", lane: 1 }] },
    p2: { units: [{ card: "core-008", lane: 1 }] },
  });
  const store = testStore(view, fight);
  render(
    <BattlegroundsContext.Provider value={store}>
      <FightStrip fight={fight} firings={[]} shown={null} />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("the fight strip's hero power", () => {
  it("spent power reads unusable with its uses left on the badge, says it is spent once on inspect, and never uses on tap", () => {
    const base = shopView({ powerUses: 3, powerRefusal: "Three Wishes is spent for this game." });
    const view = { ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-zephrys" } : seat)) };
    const store = strip(view);
    const icon = screen.getByTestId(bgTestid.powerIcon("bg-hero-zephrys"));
    expect(icon.dataset["state"]).toBe("unusable");
    expect(icon.textContent).toContain("0 left");
    fireEvent.focus(icon);
    // #10318: the sentence says it whole, so "0 uses left" does not follow it.
    const said = screen.getByTestId(bgTestid.iconPreview).querySelector(".bg-iconpreview__extra");
    expect(said?.textContent).toBe("Three Wishes is spent for this game.");
    fireEvent.click(icon);
    expect(store.acted).toEqual([]);
  });

  it("#10556 a recharging power counts down on the fight's badge as in the shop", () => {
    const round = shopView().round;
    const withPower = (powerRound: number): BgView => {
      const base = shopView({ powerRound });
      return { ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-drake-breeder" } : seat)) };
    };
    strip(withPower(round + 2));
    const icon = screen.getByTestId(bgTestid.powerIcon("bg-hero-drake-breeder"));
    expect(icon.querySelector(".bg-power__left")?.textContent).toBe("In 2 rounds");
    fireEvent.focus(icon);
    expect(screen.getByTestId(bgTestid.iconPreview).textContent).toContain("Usable again in 2 rounds");
    cleanup();
    strip(withPower(round + 1));
    expect(screen.getByTestId(bgTestid.powerIcon("bg-hero-drake-breeder")).querySelector(".bg-power__left")?.textContent).toBe("Next round");
  });
});
