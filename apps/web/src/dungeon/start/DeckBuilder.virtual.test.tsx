// #9905: the dungeon start pool is virtual (#2334), as the deck editor's is (#7190). A browser
// lays the grid out; here the page's layout is the shape and the view this file gives
// poolWindow.ts's reads, so the rows it mounts follow a view a test moves. Without the mock (a test's
// jsdom) the grid draws every card, so an unmocked test would prove nothing.

import type { RunPoolCard } from "@jackioh/run";
import type { CatalogSnapshot } from "@jackioh/validator";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import {
  DEFAULT_FILTER,
  DEFAULT_SORT,
  matchesFilter,
  searchTerms,
  sortPool,
} from "../../game/deckbuilder/filters.ts";
import { POOL_FIRST_CARDS, poolWindow, type PoolBand, type PoolShape } from "../../game/deckbuilder/poolWindow.ts";
import { CARD_POOL, DB_RESULT_COUNT, DB_SEARCH, filterTypeId, poolCardId } from "../../game/deckbuilder/testids.ts";
import { DeckBuilder } from "./DeckBuilder.tsx";

/** What the page says of the grid's layout: null where it has none. */
const layout = vi.hoisted(() => ({
  shape: null as PoolShape | null,
  band: { top: 0, bottom: 0 } as PoolBand,
}));

vi.mock("../../game/deckbuilder/poolWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../game/deckbuilder/poolWindow.ts")>()),
  clippingBoxes: () => [],
  readShape: () => layout.shape,
  readBand: () => layout.band,
}));

const SHAPE: PoolShape = { columns: 4, rowHeight: 100, rowGap: 10, paddingTop: 10 };
const TOP: PoolBand = { top: 0, bottom: 300 };

/** A large unlocked pool: the first 120 deckable catalog cards, in catalog order. */
const ALL_IDS = Object.keys(CATALOG)
  .filter((id) => CATALOG[id]?.rarity !== "Token")
  .slice(0, 120);

function offeredOf(ids: readonly string[]): RunPoolCard[] {
  return ids.map((id) => {
    const def = CATALOG[id];
    if (def === undefined) throw new Error(`no catalog card ${id}`);
    return {
      id,
      name: def.name,
      rarity: def.rarity as RunPoolCard["rarity"],
      set: def.set,
      cardType: def.type,
      tags: [...def.tags],
      immutable: false,
      immutableRadiant: false,
    };
  });
}

const CATALOG_HERE: CatalogSnapshot = { version: "bundled", cards: CATALOG };

/** The pool DeckBuilder computes for the large offered list under the default filter and sort. */
function expectedPool(): string[] {
  const terms = searchTerms(DEFAULT_FILTER.search);
  const ids = ALL_IDS.filter((id) => {
    const def = CATALOG[id];
    return def !== undefined && matchesFilter(def, DEFAULT_FILTER, terms);
  });
  return sortPool(ids, CATALOG_HERE, DEFAULT_SORT);
}

function show(onToggle: (id: string) => void = () => undefined) {
  return render(
    <DeckBuilder
      offered={offeredOf(ALL_IDS)}
      picked={[]}
      onToggle={onToggle}
      slots={[2, 0, 0, 0, 0, 0]}
      filled={[0, 0, 0, 0, 0, 0]}
      starterSize={10}
    />,
  );
}

function mountedIds(container: HTMLElement): string[] {
  return [...container.querySelectorAll<HTMLElement>(".db-item")].map((item) => item.getAttribute("data-card") ?? "");
}

beforeEach(() => {
  layout.shape = SHAPE;
  layout.band = TOP;
});

afterEach(() => {
  cleanup();
  layout.shape = null;
  layout.band = TOP;
});

describe("#9905 the dungeon start pool mounts windowed rows", () => {
  it("mounts only the rows the view and its overscan reach, under tracks that hold every row", () => {
    const { container, getByTestId, queryByTestId } = show();
    const pool = expectedPool();
    expect(pool.length).toBeGreaterThan(POOL_FIRST_CARDS);
    const reach = poolWindow(pool.length, SHAPE, TOP);
    const rows = pool.slice(reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns);

    expect(mountedIds(container)).toEqual(rows);
    expect(rows.length).toBeLessThan(pool.length);
    expect(queryByTestId(poolCardId(pool[pool.length - 1] ?? ""))).toBeNull();

    const grid = getByTestId(CARD_POOL);
    expect(grid).toHaveClass("db-pool--virtual");
    expect(grid.style.gridTemplateRows).toBe(`repeat(${String(Math.ceil(pool.length / SHAPE.columns))}, 100px)`);
  });

  it("draws the first screenful first, then settles the window before paint", () => {
    const drawn: number[] = [];
    render(
      <Profiler
        id="dungeon-pool"
        onRender={() => {
          drawn.push(document.querySelectorAll(".db-card").length);
        }}
      >
        <DeckBuilder
          offered={offeredOf(ALL_IDS)}
          picked={[]}
          onToggle={() => undefined}
          slots={[2, 0, 0, 0, 0, 0]}
          filled={[0, 0, 0, 0, 0, 0]}
          starterSize={10}
        />
      </Profiler>,
    );
    const pool = expectedPool();
    const reach = poolWindow(pool.length, SHAPE, TOP);
    const windowed = (reach.lastRow - reach.firstRow + 1) * SHAPE.columns;
    expect(drawn[0]).toBe(POOL_FIRST_CARDS);
    expect(drawn[drawn.length - 1]).toBe(windowed);
  });

  it("adds a mounted card through its detail view", () => {
    const onToggle = vi.fn((_id: string): void => undefined);
    show(onToggle);
    const target = expectedPool()[0] ?? "";
    expect(target).not.toBe("");

    fireEvent.click(screen.getByTestId(poolCardId(target)));
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(onToggle).toHaveBeenCalledExactlyOnceWith(target);
  });

  it("filtering narrows the mounted rows to the matches", () => {
    const { container } = show();
    const total = expectedPool().length;

    fireEvent.click(screen.getByTestId(filterTypeId("Spell")));
    const count = Number(screen.getByTestId(DB_RESULT_COUNT).getAttribute("data-count"));
    expect(count).toBeGreaterThan(0);
    expect(count).toBeLessThan(total);

    const matches = expectedPool().filter((id) => CATALOG[id]?.type === "Spell");
    expect(matches).toHaveLength(count);
    const reach = poolWindow(matches.length, SHAPE, TOP);
    expect(mountedIds(container)).toEqual(
      matches.slice(reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns),
    );

    // The matches draw under the virtual tracks, and a search for nothing matches nothing.
    expect(screen.getByTestId(CARD_POOL)).toHaveClass("db-pool--virtual");
    fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: "xyznothing" } });
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "0");
    expect(mountedIds(container)).toEqual([]);
  });

  it("scrolling mounts the rows the view reaches and drops those it leaves", () => {
    const { container } = show();
    const pool = expectedPool();
    expect(screen.queryByTestId(poolCardId(pool[pool.length - 1] ?? ""))).toBeNull();

    const band = { top: 1100, bottom: 1400 };
    layout.band = band;
    act(() => {
      fireEvent.scroll(screen.getByTestId(CARD_POOL));
    });
    const reach = poolWindow(pool.length, SHAPE, band);
    expect(mountedIds(container)).toEqual(
      pool.slice(reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns),
    );
    expect(container.querySelector(`[data-card="${pool[0] ?? ""}"]`)).toBeNull();
  });
});
