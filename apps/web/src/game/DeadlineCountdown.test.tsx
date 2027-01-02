// #10613: the Battlegrounds shop and a puzzle Rush show one countdown. The real wrappers are
// rendered, so what each passes to the shared readout is what is checked.

import { readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CLOCK_URGENT_SECONDS } from "../battlegrounds/config.ts";
import { ShopClock } from "../battlegrounds/ShopClock.tsx";
import { bgTestid } from "../battlegrounds/testids.ts";
import { RUSH_URGENT_MS } from "../puzzles/config.ts";
import { RushClock } from "../puzzles/RushClock.tsx";
import { puzzlesTestid } from "../puzzles/testids.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { files } from "../test/sourceFiles.ts";
import { MS_PER_SECOND } from "./clockConstants.ts";
import { anchorDeadline } from "./net.ts";
import { DeadlineCountdown } from "./DeadlineCountdown.tsx";

const NOW = 1_700_000_000_000;

/** The monotonic reading the tests hold still while the wall clock steps. */
let monoNow = 1_000_000;
const monotonic = (): number => monoNow;

beforeEach(() => {
  monoNow = 1_000_000;
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
});

/** Both clocks with `left` ms to go, anchored to the monotonic clock. */
function both(left: number): { shop: HTMLElement; rush: HTMLElement } {
  render(
    <>
      <ShopClock deadline={monoNow + left} monotonic={monotonic} />
      <RushClock deadline={monoNow + left} monotonic={monotonic} />
    </>,
  );
  return { shop: screen.getByTestId(bgTestid.clock), rush: screen.getByTestId(puzzlesTestid.rushClock) };
}

describe("the deadline countdown", () => {
  it.each([
    [125_000, "2:05"],
    [65_000, "1:05"],
    [44_300, "0:45"],
    [1, "0:01"],
    [0, "0:00"],
    [-5_000, "0:00"],
  ])("the shop and Rush clocks print the same text for the same deadline (%i ms)", (left, text) => {
    const { shop, rush } = both(left);
    expect(shop.textContent).toBe(`Time left ${text}`);
    expect(rush.textContent).toBe(shop.textContent);
  });

  it("each clock turns urgent exactly at its own threshold", () => {
    const shopAt = CLOCK_URGENT_SECONDS * MS_PER_SECOND;
    for (const [left, shopUrgent, rushUrgent] of [
      [RUSH_URGENT_MS + 1, null, "false"],
      [RUSH_URGENT_MS, null, "true"],
      [shopAt + 1, null, "true"],
      [shopAt, "true", "true"],
    ] as const) {
      const { shop, rush } = both(left);
      expect(shop.getAttribute("data-urgent"), `shop at ${String(left)}`).toBe(shopUrgent);
      expect(rush.getAttribute("data-urgent"), `rush at ${String(left)}`).toBe(rushUrgent);
      cleanup();
    }
  });

  it("only TimeLeft.tsx draws the Time left label", () => {
    const src = join(dirname(fileURLToPath(import.meta.url)), "..");
    const drawing = [...files(src, ".ts", { excludeTests: true }), ...files(src, ".tsx", { excludeTests: true })]
      .filter((path) => readFileSync(path, "utf8").includes('t("Time left")'))
      .map((path) => relative(src, path));
    expect(drawing).toEqual(["game/TimeLeft.tsx"]);
  });

  it("both clocks are timers named Time left", () => {
    both(20_000);
    expect(screen.getAllByRole("timer", { name: "Time left" })).toHaveLength(2);
  });

  it("R6516000 a hidden tab draws nothing and showing it draws the time at once", () => {
    const { shop, rush } = both(60_000);
    act(() => {
      setVisibility("hidden");
      monoNow += 5_000;
      vi.advanceTimersByTime(5_000);
    });
    expect([shop.textContent, rush.textContent]).toEqual(["Time left 1:00", "Time left 1:00"]);
    act(() => {
      setVisibility("visible");
    });
    expect([shop.textContent, rush.textContent]).toEqual(["Time left 0:55", "Time left 0:55"]);
  });

  it("a wall-clock step moves neither clock", () => {
    const { shop, rush } = both(60_000);
    expect([shop.textContent, rush.textContent]).toEqual(["Time left 1:00", "Time left 1:00"]);
    act(() => {
      vi.setSystemTime(NOW + 30_000);
      vi.advanceTimersByTime(1_000);
    });
    expect([shop.textContent, rush.textContent]).toEqual(["Time left 1:00", "Time left 1:00"]);
    act(() => {
      vi.setSystemTime(NOW - 30_000);
      vi.advanceTimersByTime(1_000);
    });
    expect([shop.textContent, rush.textContent]).toEqual(["Time left 1:00", "Time left 1:00"]);
  });

  it("a server deadline anchored at receipt survives a wall-clock step, like the pre-battle countdown", () => {
    // A battle starting in 20 s on the server's clock, anchored the way BattleScreen anchors it.
    const serverNow = NOW + 3_600_000;
    const startsAtMono = anchorDeadline(serverNow + 20_000, serverNow, monotonic);
    expect(startsAtMono).toBe(monoNow + 20_000);
    render(
      <DeadlineCountdown
        deadline={startsAtMono}
        tickMs={MS_PER_SECOND}
        urgentMs={10_000}
        className="puzzle-clock"
        testid="pre-battle"
        monotonic={monotonic}
      />,
    );
    expect(screen.getByTestId("pre-battle").textContent).toContain("0:20");
    act(() => {
      vi.setSystemTime(NOW + 60_000);
      vi.advanceTimersByTime(1_000);
    });
    expect(screen.getByTestId("pre-battle").textContent).toContain("0:20");
    act(() => {
      vi.setSystemTime(NOW - 60_000);
      vi.advanceTimersByTime(1_000);
    });
    expect(screen.getByTestId("pre-battle").textContent).toContain("0:20");
  });
});
