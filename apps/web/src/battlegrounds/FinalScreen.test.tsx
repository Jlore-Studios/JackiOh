// The viewer's place, and everyone's (R9261002): out while the others play on, and the last screen of a lobby that bots
// played out on the real module.

import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgView } from "@jackioh/run";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import { expectEmptyState } from "../test/empty.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { BattlegroundsContext } from "./store.ts";
import { playedLobby, seenBy, shopView, testStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

/** Played as the file loads, for all of its tests. */
const { over } = playedLobby();

function show(view: BgView, ways: { onAgain?: () => void; onLeave?: () => void } = {}): void {
  render(
    <BattlegroundsContext.Provider value={testStore(view)}>
      <BattlegroundsScreen {...ways} />
    </BattlegroundsContext.Provider>,
  );
}

const at = (testId: string): HTMLElement => screen.getByTestId(testId);

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("R9261002 the last screen", () => {
  describe("#10318 the viewer's own row on opening", () => {
    const ROW = 300;
    let height = 700;
    let resized: () => void = () => undefined;

    /** Rows of 300 px in a list 700 px high, which scrolls as one does. */
    beforeEach(() => {
      height = 700;
      vi.stubGlobal(
        "ResizeObserver",
        class {
          constructor(callback: () => void) {
            resized = callback;
          }
          observe(): void {}
          disconnect(): void {
            resized = () => undefined;
          }
        },
      );
      vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
        const list = this.closest(".bg-places");
        const row = [...document.querySelectorAll(".bg-placed")].indexOf(this);
        return row < 0 ? new DOMRect(0, 100, 300, height) : new DOMRect(0, 100 + ROW * row - (list?.scrollTop ?? 0), 300, ROW);
      });
    });

    afterEach(() => {
      vi.restoreAllMocks();
      vi.unstubAllGlobals();
    });

    const open = (place: number): HTMLElement => {
      const view = seenBy(over, over.seats.findIndex((seat) => seat.place === place));
      // Strict: an effect that runs twice leaves the list where it was.
      render(
        <StrictMode>
          <BattlegroundsContext.Provider value={testStore(view)}>
            <BattlegroundsScreen />
          </BattlegroundsContext.Provider>
        </StrictMode>,
      );
      return at(bgTestid.places);
    };

    it.each([
      [1, 0],
      [2, 0],
      [4, 500],
      [8, 1700],
    ])("opens as far down as place %i reaches", (place, down) => {
      expect(open(place).scrollTop).toBe(down);
    });

    it("stays in view as the header grows, until the list is taken in hand", () => {
      const list = open(8);
      height = 650;
      resized();
      expect(list.scrollTop).toBe(1750);
      fireEvent.wheel(list);
      list.scrollTop = 0;
      height = 600;
      resized();
      expect(list.scrollTop).toBe(0);
    });
  });

  it.each([1, 5, 8])("lists every place, for the one who took place %i", (place) => {
    const view = seenBy(over, over.seats.findIndex((seat) => seat.place === place));
    show(view);
    expect(within(at(bgTestid.place)).getByRole("heading", { level: 1 }).textContent).toBe(`Place ${String(place)} of 8`);
    const rows = [...at(bgTestid.places).querySelectorAll<HTMLElement>(".bg-placed")];
    expect(rows.map((row) => row.querySelector(".bg-placed__place > [aria-hidden]")?.textContent)).toEqual(["1", "2", "3", "4", "5", "6", "7", "8"]);
    const { heroes, augments } = bgContent();
    let cards = 0;
    for (const seat of view.seats) {
      const row = at(bgTestid.placed(seat.seat));
      expect(within(row).getByRole("heading", { level: 2 }).textContent).toBe(seat.seat === view.seat ? "You" : seat.name);
      const hero = heroes[seat.hero ?? ""];
      expect(hero === undefined ? "" : row.textContent).toContain(hero === undefined ? "" : entryName(hero));
      const units = seat.finish?.units ?? [];
      // R9948000: the Units in front, then those in the backrow beside its cards.
      const lists = [units.filter((unit) => unit.backrow !== true), units.filter((unit) => unit.backrow === true), seat.finish?.backrow ?? []];
      const wanted = lists.flat().map(({ id }) => id);
      expect([...row.querySelectorAll<HTMLElement>("[data-card]")].map((card) => card.dataset["card"])).toEqual(wanted);
      cards += wanted.length;
      for (const id of seat.finish?.augments ?? []) expect(row.textContent).toContain(augments[id]?.name);
    }
    expect(cards).toBeGreaterThan(8);
    expect(view.seats.some((seat) => (seat.finish?.augments ?? []).length > 0)).toBe(true);
    // The list scrolls inside the screen, so the arrow keys start there.
    expect(at(bgTestid.places)).toHaveFocus();
  });

  it("R2108000 a seat that left no warband draws the shared empty state", () => {
    const view = seenBy(over, 0);
    const seats = view.seats.map((seat) => {
      if (seat.seat === 1) return { ...seat, finish: { units: [], backrow: [], augments: [] } };
      if (seat.seat !== 2) return seat;
      const { finish: _finish, ...unfinished } = seat;
      return unfinished;
    });
    show({ ...view, seats });
    for (const seat of [1, 2]) {
      const words = at(bgTestid.placedNone(seat));
      expect(words.textContent).toBe("No warband");
      expect(expectEmptyState(words).querySelector("a, button")).toBeNull();
    }
    expect((view.seats[0]?.finish?.units.length ?? 0) + (view.seats[0]?.finish?.backrow.length ?? 0)).toBeGreaterThan(0);
    expect(screen.queryByTestId(bgTestid.placedNone(0))).toBeNull();
  });

  it("R9951000 the winner's portrait has won and the others are out", () => {
    show(seenBy(over, 0));
    const faces = [...at(bgTestid.places).querySelectorAll<HTMLElement>(".bg-placed > .bg-portrait")].map((portrait) => portrait.dataset["state"]);
    expect(faces).toEqual(["won", ...Array.from({ length: 7 }, () => "out")]);
  });

  it("shows each final augment's own icon beside its name", () => {
    const view = seenBy(over, 0);
    show(view);
    const { augments } = bgContent();
    const seat = view.seats.find((each) => (each.finish?.augments ?? []).length > 0) ?? view.seats[0];
    const row = at(bgTestid.placed(seat?.seat ?? 0));
    for (const id of seat?.finish?.augments ?? []) {
      const icon = within(row).getByTestId(bgTestid.augmentIcon(id));
      expect(icon.getAttribute("aria-label")).toContain(augments[id]?.name ?? id);
    }
  });

  it("starts a new game, and leaves", () => {
    const onAgain = vi.fn();
    const onLeave = vi.fn();
    show(seenBy(over, 0), { onAgain, onLeave });
    fireEvent.click(at(bgTestid.again));
    fireEvent.click(at(bgTestid.leave));
    expect(onAgain).toHaveBeenCalledOnce();
    expect(onLeave).toHaveBeenCalledOnce();
  });
});

describe("out while the game goes on", () => {
  it("says the place, keeps the standings and offers to leave", () => {
    const base = shopView();
    const onLeave = vi.fn();
    const seats = base.seats.map((seat) => (seat.seat === 0 ? { ...seat, health: 0, place: 6 } : seat));
    // In a combat too: the others' fights go on.
    for (const phase of ["shop", "combat"] as const) {
      show({ ...base, phase, seats }, { onLeave });
      expect(within(at(bgTestid.place)).getByRole("heading").textContent).toBe("Place 6 of 8");
      expect(at(bgTestid.standings)).toBeInTheDocument();
      expect(screen.queryByTestId(bgTestid.places)).toBeNull();
      expect(screen.queryByTestId(bgTestid.again)).toBeNull();
      fireEvent.click(at(bgTestid.leave));
      cleanup();
    }
    expect(onLeave).toHaveBeenCalledTimes(2);
  });
});
