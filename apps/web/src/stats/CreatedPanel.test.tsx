// The sort the Cards tab's rows and Running and Versions share (§9.11, R2089000): by every column (R3184002), Tier and
// Adjusted from the floor (R4082000), tier fit (R4083000), Decisiveness (R4552004) and AI competence (R7324001). R8229000:
// the Created cards are rows of the Cards table, which the page's own tests (routes/stats.test.tsx) draw.

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { PublicCreatedStat, PublicStatsTiers } from "../net/api.ts";
import { aiCompetence } from "../wasm/index.ts";
import { SortHeader, pressedSort, sortCreated, type CreatedSort } from "./CreatedPanel.tsx";

const COIN: PublicCreatedStat = {
  id: "coin",
  name: "The Coin",
  cost: 0,
  rarity: "token",
  set: "core",
  games: 40,
  hasEnoughGames: true,
  window: { from: "v0.5.0b", liveGames: 40, source: "live", counted: ["v0.5.0b"] },
};

const made = (over: Partial<PublicCreatedStat>): PublicCreatedStat => ({ ...COIN, ...over });
const nameOf = (_id: string, name: string): string => name;
const ids = (rows: readonly PublicCreatedStat[]): string[] => rows.map((row) => row.id);
const ADJUSTED: CreatedSort = { col: "adjustedWinRate", dir: "desc" };

describe("R3184002 the rows sort by every column", () => {
  const ROWS: PublicCreatedStat[] = [
    made({ id: "rush", name: "Rush Token", games: 55, tier: "A", adjustedWinRate: 0.53 }),
    made({ id: "sprite", name: "Spark Sprite", games: 45, tier: "B", adjustedWinRate: 0.505 }),
    made({ games: 45, tier: "B", adjustedWinRate: 0.512 }),
    made({ id: "ember", name: "Ember", games: 12, tier: null, adjustedWinRate: 0.6, hasEnoughGames: false }),
  ];

  it("R4082000 by Adjusted the best comes first, a row below the floor last either way", () => {
    expect(ids(sortCreated(ROWS, ADJUSTED, undefined, nameOf))).toEqual(["rush", "coin", "sprite", "ember"]);
    expect(ids(sortCreated(ROWS, { col: "adjustedWinRate", dir: "asc" }, undefined, nameOf))).toEqual(["sprite", "coin", "rush", "ember"]);
  });

  it("R3184002 by a figure a row with none goes last either way, and by Games the count decides", () => {
    expect(ids(sortCreated(ROWS, { col: "games", dir: "desc" }, undefined, nameOf))).toEqual(["rush", "sprite", "coin", "ember"]);
    expect(ids(sortCreated(ROWS, { col: "games", dir: "asc" }, undefined, nameOf))).toEqual(["ember", "sprite", "coin", "rush"]);
    expect(ids(sortCreated(ROWS, { col: "tier", dir: "desc" }, undefined, nameOf))).toEqual(["rush", "coin", "sprite", "ember"]);
    expect(ids(sortCreated(ROWS, { col: "tier", dir: "asc" }, undefined, nameOf))).toEqual(["sprite", "coin", "rush", "ember"]);
  });

  it("R3184002 by name the card's name sorts, ascending first", () => {
    expect(ids(sortCreated(ROWS, pressedSort(ADJUSTED, "name"), undefined, nameOf))).toEqual(["ember", "rush", "sprite", "coin"]);
    expect(ids(sortCreated(ROWS, { col: "name", dir: "desc" }, undefined, nameOf))).toEqual(["coin", "sprite", "rush", "ember"]);
  });

  it("R3184002 a figure's first press sorts descending and the next ascending, Name's ascending first", () => {
    expect(pressedSort(ADJUSTED, "games")).toEqual({ col: "games", dir: "desc" });
    expect(pressedSort({ col: "games", dir: "desc" }, "games")).toEqual({ col: "games", dir: "asc" });
    expect(pressedSort({ col: "games", dir: "asc" }, "games")).toEqual({ col: "games", dir: "desc" });
    expect(pressedSort(ADJUSTED, "name")).toEqual({ col: "name", dir: "asc" });
    expect(pressedSort(ADJUSTED, "iteration")).toEqual({ col: "iteration", dir: "asc" });
  });

  it("R3184002 a header shows its sort, and a press or Enter or Space asks for it", () => {
    const asked: string[] = [];
    render(
      <table>
        <thead>
          <tr>
            <SortHeader col="games" label="Games" sort={{ col: "games", dir: "asc" }} onSort={(col) => asked.push(col)} />
            <SortHeader col="name" label="Name" sort={{ col: "games", dir: "asc" }} onSort={(col) => asked.push(col)} />
          </tr>
        </thead>
      </table>,
    );
    const games = screen.getByRole("columnheader", { name: /Games/ });
    expect(games).toHaveTextContent("Games ↑");
    expect(games).toHaveAttribute("aria-sort", "ascending");
    expect(screen.getByRole("columnheader", { name: "Name" })).toHaveAttribute("aria-sort", "none");
    fireEvent.click(games);
    fireEvent.keyDown(games, { key: "Enter" });
    fireEvent.keyDown(games, { key: " " });
    fireEvent.keyDown(games, { key: "a" });
    expect(asked).toEqual(["games", "games", "games"]);
  });
});

describe("R4083000 by Tier the rows order by tier fit", () => {
  /** R3022000's band, 45% to 55%: B is 50% to 52.5%. */
  const TIERS: PublicStatsTiers = { center: 0, spread: 0.03, cards: 40, bandLow: 0.45, bandHigh: 0.55 };
  // A: its range 52%–56%. B, 48%–54%: 2.5 of its 6 points in B, 42%. B, 49.5%–51.5%: 1.5 of its 2 points, 75%. B with no range.
  const W = made({ id: "w", name: "W", tier: "A", adjustedWinRate: 0.53, adjustedLow: 0.52, adjustedHigh: 0.56 });
  const X = made({ id: "x", name: "X", tier: "B", adjustedWinRate: 0.51, adjustedLow: 0.48, adjustedHigh: 0.54 });
  const Y = made({ id: "y", name: "Y", tier: "B", adjustedWinRate: 0.505, adjustedLow: 0.495, adjustedHigh: 0.515 });
  const Z = made({ id: "z", name: "Z", tier: "B", adjustedWinRate: 0.52, adjustedLow: null, adjustedHigh: 0.55 });
  // Below the floor, its range and tier sent all the same.
  const FEW = made({
    id: "few",
    name: "Few",
    games: 12,
    tier: "B",
    adjustedWinRate: 0.51,
    adjustedLow: 0.4,
    adjustedHigh: 0.6,
    hasEnoughGames: false,
  });

  it("R4083000 a tier's cards order by tier fit, a card with none after, then by Adjusted", () => {
    const rows = [X, Z, W, Y];
    expect(ids(sortCreated(rows, { col: "tier", dir: "desc" }, TIERS, nameOf))).toEqual(["w", "y", "x", "z"]);
    expect(ids(sortCreated(rows, { col: "tier", dir: "asc" }, TIERS, nameOf))).toEqual(["x", "y", "z", "w"]);
    // With no band there is no fit, so a tier's cards order by Adjusted alone.
    expect(ids(sortCreated(rows, { col: "tier", dir: "desc" }, undefined, nameOf))).toEqual(["w", "z", "x", "y"]);
    // A card below the floor has no tier, and goes last either way.
    expect(ids(sortCreated([FEW, ...rows], { col: "tier", dir: "asc" }, TIERS, nameOf)).at(-1)).toBe("few");
    expect(ids(sortCreated([FEW, ...rows], { col: "tier", dir: "desc" }, TIERS, nameOf)).at(-1)).toBe("few");
  });
});

describe("R4552004 Decisiveness sorts with a row below the floor last", () => {
  it("R4552004 the most decisive comes first descending, the least first ascending, and a card below the floor last either way", () => {
    const A = made({ id: "a", name: "A", adjustedWinRate: 0.52, tier: "B", decisiveness: 0.142 });
    const B = made({ id: "b", name: "B", adjustedWinRate: 0.51, tier: "B", decisiveness: 0.25 });
    const FEW = made({ id: "few", name: "Few", games: 5, hasEnoughGames: false, decisiveness: 0.9 });
    expect(ids(sortCreated([A, FEW, B], { col: "decisiveness", dir: "desc" }, undefined, nameOf))).toEqual(["b", "a", "few"]);
    expect(ids(sortCreated([A, FEW, B], { col: "decisiveness", dir: "asc" }, undefined, nameOf))).toEqual(["a", "b", "few"]);
  });
});

describe("R7324001 the rows sort by AI competence", () => {
  // A vanilla unit, a card the sweep watches, a card the module has no figure for and the Coin.
  const ROWS: PublicCreatedStat[] = [
    made({ id: "core-008", name: "Mr. Vanilla", adjustedWinRate: 0.51 }),
    made({ id: "classic-006", name: "Watched", adjustedWinRate: 0.505 }),
    made({ id: "no-such-card", name: "Nobody", adjustedWinRate: 0.53 }),
    made({ adjustedWinRate: 0.52 }),
  ];

  it("R7324001 a card with none sorts last either way, the module's figures in order before it", () => {
    expect(aiCompetence("core-008")?.percent).toBe(100);
    expect(aiCompetence("classic-006")?.percent).toBeLessThan(100);
    const known = ROWS.filter((row) => aiCompetence(row.id) !== null)
      .map((row) => row.id)
      .sort((a, b) => (aiCompetence(b)?.percent ?? 0) - (aiCompetence(a)?.percent ?? 0));
    const none = ROWS.filter((row) => aiCompetence(row.id) === null).map((row) => row.id);
    expect(known.slice(0, 2)).toEqual(["core-008", "classic-006"]);
    expect(ids(sortCreated(ROWS, { col: "aiCompetence", dir: "desc" }, undefined, nameOf)).slice(0, known.length)).toEqual(known);
    expect(ids(sortCreated(ROWS, { col: "aiCompetence", dir: "desc" }, undefined, nameOf)).slice(known.length).toSorted()).toEqual(none.toSorted());
    expect(ids(sortCreated(ROWS, { col: "aiCompetence", dir: "asc" }, undefined, nameOf)).slice(0, known.length)).toEqual([...known].reverse());
    expect(ids(sortCreated(ROWS, { col: "aiCompetence", dir: "asc" }, undefined, nameOf)).slice(known.length).toSorted()).toEqual(none.toSorted());
  });
});
