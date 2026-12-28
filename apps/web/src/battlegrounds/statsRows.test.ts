// The rows of `/battlegrounds/stats`: their names, filters and order (#9263).

import { beforeEach, describe, expect, it } from "vitest";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { BgStatsRow } from "../net/battlegrounds.ts";
import { bgContent } from "./content.ts";
import { bestFirst, filtered, linesOf, NO_FILTER, NO_TRIBE, sorted, STAT_COLUMNS, tiersIn, tribesIn, type StatColumn } from "./statsRows.ts";

const MIN = 20;

const row = (kind: BgStatsRow["kind"], id: string, over: Partial<BgStatsRow> = {}): BgStatsRow => ({
  kind,
  id,
  games: 100,
  averagePlace: 4.5,
  top4Rate: 0.5,
  firstRate: 0.1,
  offers: 200,
  picks: 100,
  pickRate: 0.5,
  ...over,
});

const HEROES = Object.keys(bgContent().heroes).slice(0, 4);
const ids = (lines: ReturnType<typeof linesOf>): string[] => lines.map((line) => line.row.id);

beforeEach(() => {
  resetLocaleForTests();
});

describe("the rows", () => {
  it("every id the content has is named by it, whatever its kind", () => {
    const { heroes, units, spells, backrow, augments } = bgContent();
    const kinds = { hero: heroes, unit: units, spell: spells, backrow, augment: augments } as const;
    for (const [kind, entries] of Object.entries(kinds) as [BgStatsRow["kind"], object][]) {
      const lines = linesOf(Object.keys(entries).map((id) => row(kind, id)), kind, MIN);
      expect(lines.length).toBeGreaterThan(0);
      for (const line of lines) {
        expect(line.shown?.id, line.row.id).toBe(line.row.id);
        expect(line.name, line.row.id).not.toBe(line.row.id);
      }
    }
  });

  it("R9263001 an id this build does not know is a plain row by its id", () => {
    for (const kind of ["hero", "unit", "backrow", "spell", "augment"] as const) {
      expect(linesOf([row(kind, "bg-from-tomorrow")], kind, MIN)[0]).toMatchObject({ name: "bg-from-tomorrow", shown: null, tier: null, rated: true });
    }
  });
});

describe("the order", () => {
  const [a = "", b = "", c = "", few = ""] = HEROES;
  const lines = linesOf(
    [
      row("hero", a, { averagePlace: 4.2, top4Rate: 0.5, firstRate: 0.3, pickRate: 0.1, games: 50 }),
      row("hero", few, { averagePlace: 1, top4Rate: 1, firstRate: 1, pickRate: 1, games: MIN - 1 }),
      row("hero", b, { averagePlace: 3.9, top4Rate: 0.7, firstRate: 0.1, pickRate: null, games: 90 }),
      row("hero", c, { averagePlace: 5.1, top4Rate: 0.4, firstRate: 0.2, pickRate: 0.9, games: 70 }),
    ],
    "hero",
    MIN,
  );

  it.each<[StatColumn, string[], string[]]>([
    ["averagePlace", [b, a, c, few], [c, a, b, few]],
    ["top4Rate", [b, a, c, few], [c, a, b, few]],
    ["firstRate", [a, c, b, few], [b, c, a, few]],
    ["pickRate", [c, a, b, few], [a, c, b, few]],
    ["games", [b, c, a, few], [few, a, c, b]],
  ])("%s runs best first, then the other way, and a row with no rate is last both ways", (column, best, other) => {
    const sort = bestFirst(column);
    expect(ids(sorted(lines, sort))).toEqual(best);
    expect(ids(sorted(lines, { column, down: !sort.down }))).toEqual(other);
  });

  it("names run from A, and back", () => {
    const names = (down: boolean): string[] => sorted(lines, { column: "name", down }).map((line) => line.name);
    expect(names(false)).toEqual([...names(false)].sort((x, y) => x.localeCompare(y, "en")));
    expect(names(true)).toEqual([...names(false)].reverse());
  });

  it("a tie goes to the row with more games", () => {
    const tied = linesOf([row("hero", a, { games: 30 }), row("hero", b, { games: 60 })], "hero", MIN);
    for (const column of STAT_COLUMNS.filter((each) => each !== "name" && each !== "games")) {
      expect(ids(sorted(tied, bestFirst(column))), column).toEqual([b, a]);
    }
  });
});

describe("the filters", () => {
  const units = linesOf(Object.keys(bgContent().units).map((id) => row("unit", id)), "unit", MIN);

  it("a tier and a tribe narrow the Units together", () => {
    const [tribe = ""] = tribesIn(units);
    const held = filtered(units, { tier: "2", tribe });
    expect(held.length).toBeGreaterThan(0);
    expect(held.every((line) => line.tier === 2 && line.tribes.some((each) => each === tribe))).toBe(true);
    expect(held.length).toBeLessThan(filtered(units, { tier: "", tribe }).length);
    expect(filtered(units, NO_FILTER)).toEqual(units);
  });

  it("No tribe is the Units that name none, and not an id this build does not know", () => {
    const none = filtered([...units, ...linesOf([row("unit", "bg-from-tomorrow")], "unit", MIN)], { tier: "", tribe: NO_TRIBE });
    expect(none.length).toBeGreaterThan(0);
    expect(none.every((line) => line.shown !== null && line.tribes.length === 0)).toBe(true);
  });

  it("the menus hold what the rows have, lowest first", () => {
    expect(tiersIn(units)).toEqual([1, 2, 3, 4, 5, 6]);
    const augments = linesOf(Object.keys(bgContent().augments).map((id) => row("augment", id)), "augment", MIN);
    expect(tiersIn(augments)).toEqual(["silver", "gold", "prismatic"]);
    expect(tribesIn(augments)).toEqual([]);
  });
});
