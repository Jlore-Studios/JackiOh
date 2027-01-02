// The deck builder's filter and sort, kept per device (#263, savedBrowse.ts).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import DeckWorkshop from "./DeckWorkshop.tsx";
import { DEFAULT_FILTER, DEFAULT_SORT, type PoolFilter } from "./filters.ts";
import { fixtureCatalog, fixtureCollection } from "./fixtures.ts";
import { SAVED_BROWSE_KEY, isDefaultFilter, loadBrowse, saveBrowse } from "./savedBrowse.ts";
import type { StorageLike } from "./sync.ts";
import { DB_FILTER_CLEAR, DB_SEARCH, DB_SORT, DB_SORT_DIR, filterCostId } from "./testids.ts";
import { decksResponse, fakeDeckServer, memoryStorage, savedDeck } from "./testkit.ts";

const FILTERED: PoolFilter = {
  ...DEFAULT_FILTER,
  sets: new Set(["Core"]),
  costs: new Set(["2", "6+"]),
  types: new Set(["Unit"]),
  tags: new Set(["Human"]),
  keywords: new Set(["Taunt", "Rush"]),
  rarities: new Set(["Epic"]),
  search: "taunt",
  ownedOnly: false,
};

afterEach(() => {
  cleanup();
});

describe("savedBrowse", () => {
  it("reads back exactly what it saved", () => {
    const storage = memoryStorage();
    saveBrowse(storage, { filter: FILTERED, sort: { key: "name", dir: "desc" } });
    expect(loadBrowse(storage)).toEqual({ filter: FILTERED, sort: { key: "name", dir: "desc" } });
  });

  it("R3734000 round-trips the keyword chips, a copy saved before them reads as none, and a chip no card prints is dropped", () => {
    const storage = memoryStorage();
    saveBrowse(storage, { filter: { ...DEFAULT_FILTER, keywords: new Set(["Taunt"]) }, sort: DEFAULT_SORT });
    expect([...loadBrowse(storage).filter.keywords]).toEqual(["Taunt"]);
    saveBrowse(storage, { filter: DEFAULT_FILTER, sort: { key: "newest", dir: "asc" } });
    expect(loadBrowse(storage).sort).toEqual({ key: "newest", dir: "asc" });
    // A copy an older build wrote has no `keywords`.
    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify({ costs: ["2"], sort: { key: "cost", dir: "asc" } }));
    expect(loadBrowse(storage).filter.keywords.size).toBe(0);
    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify({ keywords: ["Taunt", "Retired keyword"] }));
    expect([...loadBrowse(storage).filter.keywords]).toEqual(["Taunt"]);
    // Only keywords chosen: not the defaults, so the key stays.
    saveBrowse(storage, { filter: { ...DEFAULT_FILTER, keywords: new Set(["Rush"]) }, sort: DEFAULT_SORT });
    expect(storage.data.has(SAVED_BROWSE_KEY)).toBe(true);
    expect(isDefaultFilter({ ...DEFAULT_FILTER, keywords: new Set(["Rush"]) })).toBe(false);
  });

  it("R5528000 exclusions round-trip through storage, and a copy with no exclusion fields loads as now", () => {
    const storage = memoryStorage();
    saveBrowse(storage, { filter: { ...DEFAULT_FILTER, excludedTags: new Set(["Book"]) }, sort: DEFAULT_SORT });
    expect(storage.data.has(SAVED_BROWSE_KEY)).toBe(true);
    expect(loadBrowse(storage).filter.excludedTags).toEqual(new Set(["Book"]));
    expect(isDefaultFilter(loadBrowse(storage).filter)).toBe(false);

    // A copy an older build wrote has no exclusion fields: it loads with empty exclusions.
    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify({ tags: ["Human"], sort: { key: "cost", dir: "asc" } }));
    const back = loadBrowse(storage);
    expect([...back.filter.tags]).toEqual(["Human"]);
    expect(back.filter.excludedTags.size).toBe(0);
    expect(back.filter.excludedSets.size).toBe(0);
    expect(back.filter.excludedCosts.size).toBe(0);
    expect(back.filter.excludedTypes.size).toBe(0);
    expect(back.filter.excludedKeywords.size).toBe(0);
    expect(back.filter.excludedRarities.size).toBe(0);
    expect(isDefaultFilter({ ...DEFAULT_FILTER, excludedTags: new Set(["Book"]) })).toBe(false);
    expect(isDefaultFilter(DEFAULT_FILTER)).toBe(true);
  });

  it("R10929000 a class filter is saved, and a copy from before it still loads", () => {
    const storage = memoryStorage();
    const filter: PoolFilter = { ...DEFAULT_FILTER, classes: new Set(["Scholar"]), excludedClasses: new Set(["Neutral"]) };
    saveBrowse(storage, { filter, sort: DEFAULT_SORT });
    expect(loadBrowse(storage).filter).toEqual(filter);
    expect(isDefaultFilter({ ...DEFAULT_FILTER, classes: new Set(["Scholar"]) })).toBe(false);
    expect(isDefaultFilter({ ...DEFAULT_FILTER, excludedClasses: new Set(["Scholar"]) })).toBe(false);

    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify({ tags: ["Human"], sort: { key: "cost", dir: "asc" } }));
    const old = loadBrowse(storage).filter;
    expect([...old.tags]).toEqual(["Human"]);
    expect(old.classes.size + old.excludedClasses.size).toBe(0);
    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify({ classes: ["Scholar", "Retired class"] }));
    expect([...loadBrowse(storage).filter.classes]).toEqual(["Scholar"]);
  });

  it("removes the key when filter and sort are both back at their defaults", () => {
    const storage = memoryStorage();
    saveBrowse(storage, { filter: FILTERED, sort: DEFAULT_SORT });
    expect(storage.data.has(SAVED_BROWSE_KEY)).toBe(true);
    saveBrowse(storage, { filter: DEFAULT_FILTER, sort: DEFAULT_SORT });
    expect(storage.data.has(SAVED_BROWSE_KEY)).toBe(false);
  });

  it("keeps a non-default sort when the filter is cleared, with no filter in the saved copy", () => {
    const storage = memoryStorage();
    saveBrowse(storage, { filter: FILTERED, sort: { key: "attack", dir: "asc" } });
    saveBrowse(storage, { filter: DEFAULT_FILTER, sort: { key: "attack", dir: "asc" } });
    const back = loadBrowse(storage);
    expect(isDefaultFilter(back.filter)).toBe(true);
    expect(back.sort).toEqual({ key: "attack", dir: "asc" });
  });

  it("reads nothing, garbage or a stale copy as the defaults, keeping only what still exists", () => {
    const storage = memoryStorage();
    expect(loadBrowse(storage)).toEqual({ filter: DEFAULT_FILTER, sort: DEFAULT_SORT });
    expect(loadBrowse(null)).toEqual({ filter: DEFAULT_FILTER, sort: DEFAULT_SORT });

    storage.setItem(SAVED_BROWSE_KEY, "{not json");
    expect(loadBrowse(storage)).toEqual({ filter: DEFAULT_FILTER, sort: DEFAULT_SORT });
    storage.setItem(SAVED_BROWSE_KEY, "[1,2]");
    expect(loadBrowse(storage)).toEqual({ filter: DEFAULT_FILTER, sort: DEFAULT_SORT });

    storage.setItem(
      SAVED_BROWSE_KEY,
      JSON.stringify({
        costs: ["3", "nine"],
        // R8851000: Automa-α is a tag no card carries any more.
        tags: ["Human", "Automa-α", "Retired tag"],
        types: "Unit",
        search: 7,
        ownedOnly: "yes",
        sort: { key: "color", dir: "asc" },
      }),
    );
    const back = loadBrowse(storage);
    expect([...back.filter.costs]).toEqual(["3"]);
    expect([...back.filter.tags]).toEqual(["Human"]);
    expect(back.filter.types.size).toBe(0);
    expect(back.filter.search).toBe("");
    expect(back.filter.ownedOnly).toBe(true);
    expect(back.sort).toEqual(DEFAULT_SORT);
  });

  it("swallows a storage that throws on every access", () => {
    const broken: StorageLike = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
      removeItem: () => {
        throw new Error("denied");
      },
    };
    expect(() => {
      saveBrowse(broken, { filter: FILTERED, sort: DEFAULT_SORT });
    }).not.toThrow();
    expect(loadBrowse(broken)).toEqual({ filter: DEFAULT_FILTER, sort: DEFAULT_SORT });
  });
});

describe("the workshop remembers its filters and sort", () => {
  const catalog = fixtureCatalog();
  const collection = fixtureCollection();

  function mount(storage: ReturnType<typeof memoryStorage>): () => void {
    const data = decksResponse([savedDeck("deck-a", "Aggro", [], 1)], [], catalog.version);
    const server = fakeDeckServer();
    server.seed(data);
    const { unmount } = render(
      <DeckWorkshop
        catalog={catalog}
        collection={collection}
        data={data}
        profileId="browse-memory"
        api={server.api}
        storage={storage}
        initialOpen={{ kind: "deck", id: "deck-a" }}
      />,
    );
    return unmount;
  }

  it("restores them on the next visit, and Clear filters clears the saved filter", () => {
    const storage = memoryStorage();
    const unmount = mount(storage);
    fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: "taunt" } });
    fireEvent.click(screen.getByTestId(filterCostId("2")));
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    unmount();

    mount(storage);
    expect(screen.getByTestId(DB_SEARCH)).toHaveValue("taunt");
    expect(screen.getByTestId(filterCostId("2"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(DB_SORT)).toHaveValue("name");

    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(screen.getByTestId(DB_SEARCH)).toHaveValue("");
    expect(isDefaultFilter(loadBrowse(storage).filter)).toBe(true);
    expect(loadBrowse(storage).sort.key).toBe("name");

    // With the sort back at its default too, nothing is left under the key.
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: DEFAULT_SORT.key } });
    if (screen.getByTestId(DB_SORT_DIR).getAttribute("data-dir") !== DEFAULT_SORT.dir) {
      fireEvent.click(screen.getByTestId(DB_SORT_DIR));
    }
    expect(storage.data.has(SAVED_BROWSE_KEY)).toBe(false);
  });
});
