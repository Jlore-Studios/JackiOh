// #7222: the pile sheet's grid windows its rows like the pool's. A browser lays the grid
// out; here the page's layout is the shape and the view this file gives poolWindow.ts's reads,
// so the rows it mounts follow a view that a test moves. What a real layout says of them is e2e's
// (24-library-browse.cy.ts). The unwidowed grid's contracts are sheetClose.test.tsx's and
// swipe.test.tsx's, which run with no layout and draw every card.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { baseView } from "../../test/fixtures.ts";
import { must } from "../../test/stubServer.ts";
import { faceModel } from "../model.ts";
import { CardListSheet, type CardListDescriptor, type CardListEntry, type CardListSource } from "./CardList.tsx";
import { mountedAt, POOL_FIRST_CARDS, poolWindow, type PoolBand, type PoolShape } from "../../game/deckbuilder/poolWindow.ts";
import {
  INSPECT_LIST_BACK,
  INSPECT_LIST_CARD,
  INSPECT_LIST_COUNT,
  INSPECT_LIST_DETAIL,
} from "./testids.ts";

/** What the page says of the grid's layout; null where it has none. */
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

const lookup = lookupFromDefs(CATALOG);

function face(defId: string) {
  return faceModel({ defId, def: must(CATALOG[defId], defId), radiant: false });
}

const IDS = Object.keys(CATALOG).slice(0, 59);

/** A 60-entry library dialog: grouped faces, counted entries near the front and the unknown back last. */
function libraryEntries(onPlay: () => void): CardListEntry[] {
  const specs: { defId: string; count?: number }[] = [
    ...IDS.slice(0, 5).map((defId) => ({ defId })),
    { defId: must(IDS[57], "the 58th id"), count: 2 },
    { defId: must(IDS[58], "the 59th id"), count: 3 },
    ...IDS.slice(5, 57).map((defId) => ({ defId })),
  ];
  const entries: CardListEntry[] = specs.map((spec, at) => {
    const entry: CardListEntry = { key: `pile-${String(at)}`, face: face(spec.defId) };
    if (spec.count !== undefined) entry.count = spec.count;
    return entry;
  });
  const withPlay = must(entries[1], "the second pile entry");
  entries[1] = {
    ...withPlay,
    play: { testId: "pile-play-test", glow: true, onPlay },
  };
  const reasoned = must(entries[2], "the third pile entry");
  const reasonFace = reasoned.face;
  if (reasonFace === null) throw new Error("the third pile entry has no face");
  entries[2] = { ...reasoned, face: { ...reasonFace, playReason: "Not while it sleeps" } };
  entries.push({ key: "unknown", face: null, count: 4 });
  return entries;
}

function renderSheet(entries: readonly CardListEntry[], onClose: () => void): ReactElement {
  return (
    <CatalogContext.Provider value={lookup}>
      <CardListSheet title="Your library" entries={entries} order="Order hidden" onClose={onClose} />
    </CatalogContext.Provider>
  );
}

/** The mounted faces in the grid's order, each as `name×count`. The sheet portals to the body. */
function mounted(): string[] {
  return [...document.querySelectorAll<HTMLElement>(`[data-testid="${INSPECT_LIST_CARD}"]`)].map(
    (card) => `${card.dataset.defName ?? ""}×${card.dataset.count ?? ""}`,
  );
}

function sheetGrid(): HTMLElement {
  return must(document.querySelector<HTMLElement>(".inspect-list-grid--sheet"), "the sheet grid");
}

function expected(entries: readonly CardListEntry[], from: number, to: number): string[] {
  return entries.slice(from, to).map((entry) => `${entry.face?.name ?? ""}×${String(entry.count ?? 1)}`);
}

const SHAPE: PoolShape = { columns: 4, rowHeight: 200, rowGap: 8, paddingTop: 4 };
const TOP: PoolBand = { top: 0, bottom: 600 };

/** Scrolls the sheet's grid to show `band`, as the browser does. */
function scrollTo(band: PoolBand): void {
  layout.band = band;
  fireEvent.scroll(sheetGrid());
}

beforeEach(() => {
  layout.shape = SHAPE;
  layout.band = TOP;
});

afterEach(() => {
  cleanup();
});

describe("#7222 the pile sheet windows its grid like the pool", () => {
  it("mounts only the viewport-near rows of a 60-entry library dialog, in order and under the full count", () => {
    const entries = libraryEntries(vi.fn());
    render(renderSheet(entries, vi.fn()));
    const reach = poolWindow(entries.length, SHAPE, TOP);

    const cards = mounted();
    expect(cards).toEqual(expected(entries, reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns));
    expect(cards.length).toBeLessThan(60);
    expect(cards.length).toBe((reach.lastRow - reach.firstRow + 1) * SHAPE.columns);

    // The header still counts the faces represented, not the tiles mounted.
    expect(screen.getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent("66 cards");
    // Grouping badges survive windowing (the unknown back's ×4 badge mounts with its row on scroll).
    expect(screen.getByText("×2")).toBeInTheDocument();
    expect(screen.getByText("×3")).toBeInTheDocument();

    // Each mounted tile sits in its own cell, under row tracks that hold every row. The tracks
    // grow past face height where a tile's Play button or play reason needs it: pile rows are not
    // one height, so fixed face-height tracks would paint those controls under the next row's tile.
    const grid = sheetGrid();
    expect(grid).toHaveClass("inspect-list-grid--virtual");
    expect(grid.style.gridTemplateRows).toBe("repeat(15, minmax(200px, auto))");
    const items = [...grid.querySelectorAll<HTMLElement>("li.inspect-list-item")].map(
      (item) => must(item.firstElementChild, "the tile") as HTMLElement,
    );
    expect(items.slice(0, 5).map((item) => (item as HTMLElement).style.gridArea)).toEqual([
      "1 / 1 / 2 / 2",
      "1 / 2 / 2 / 3",
      "1 / 3 / 2 / 4",
      "1 / 4 / 2 / 5",
      "2 / 1 / 3 / 2",
    ]);
    // A Play button and a play reason stand under their faces in the wrapper's flow: the wrapper
    // takes the cell, while the face button inside it stays static, as before windowing.
    const wrappers = items.filter((item) => item.hasAttribute("data-playable"));
    expect(wrappers.length).toBeGreaterThan(0);
    for (const wrapper of wrappers) {
      expect(wrapper).toHaveClass("inspect-list-placed");
      // The wrapper stays in the grid's flow so its track grows around its controls: nothing here
      // takes it out of flow, and the face button inside it takes no cell of its own.
      expect(wrapper.style.position).toBe("");
      const face = must(
        wrapper.querySelector<HTMLElement>(`[data-testid="${INSPECT_LIST_CARD}"]`),
        "the wrapped face",
      );
      expect(face.style.gridArea).toBe("");
      expect(face).not.toHaveClass("inspect-list-placed");
    }
    // Lone faces take their own cell but likewise stay in flow, at face height.
    for (const item of items.filter((item) => !item.hasAttribute("data-playable"))) {
      expect(item.style.position).toBe("");
    }
  });

  it("a scroll mounts the rows it brings near and drops the first, leaving tracks and counts", () => {
    const entries = libraryEntries(vi.fn());
    render(renderSheet(entries, vi.fn()));
    const tracks = sheetGrid().style.gridTemplateRows;

    const band = { top: 2000, bottom: 2600 };
    act(() => {
      scrollTo(band);
    });
    const reach = poolWindow(entries.length, SHAPE, band);
    expect(reach.firstRow).toBeGreaterThan(0);
    expect(mounted()).toEqual(
      expected(entries, reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns),
    );
    expect(mounted()).not.toContain(`${entries[0]?.face?.name ?? ""}×1`);
    expect(
      sheetGrid().style.gridTemplateRows,
    ).toBe(tracks);
    expect(screen.getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent("66 cards");
    // The rows brought near include the unknown back and its badge.
    expect(screen.getByText("×4")).toBeInTheDocument();
  });

  it("keeps Play buttons and play reasons, and Back refocuses the opened tile after a scroll", () => {
    const onPlay = vi.fn();
    const onClose = vi.fn();
    const entries = libraryEntries(onPlay);
    render(renderSheet(entries, onClose));

    // The listed card's Play and its neighbour's reason mount with their faces.
    expect(screen.getByTestId("pile-play-test")).toHaveTextContent("Play");
    expect(screen.getByText("Not while it sleeps")).toBeInTheDocument();

    act(() => {
      scrollTo({ top: 2000, bottom: 2600 });
    });
    const tiles = screen.getAllByTestId(INSPECT_LIST_CARD);
    const tile = must(tiles[0], "the first mounted tile");
    const key = must(tile.closest("[data-entry-key]"), "the tile's key").getAttribute("data-entry-key");
    fireEvent.click(tile);

    expect(screen.getByTestId(INSPECT_LIST_DETAIL)).toBeInTheDocument();
    const back = screen.getByTestId(INSPECT_LIST_BACK);
    expect(back).toHaveFocus();

    fireEvent.click(back);
    expect(screen.queryByTestId(INSPECT_LIST_DETAIL)).toBeNull();
    expect(document.activeElement?.getAttribute("data-entry-key")).toBe(key);
  });

  it("keeps the focused tile mounted when the view scrolls away, and drops it on blur", () => {
    const entries = libraryEntries(vi.fn());
    render(renderSheet(entries, vi.fn()));
    const first = must(screen.getAllByTestId(INSPECT_LIST_CARD)[0], "the first tile");
    act(() => {
      first.focus();
    });
    expect(first).toHaveFocus();

    act(() => {
      scrollTo({ top: 6000, bottom: 6300 });
    });
    const kept = must(
      document.querySelector<HTMLElement>(`[data-entry-key="${must(entries[0], "the first entry").key}"]`),
      "the held tile",
    );
    expect(kept).toBe(first);
    expect(kept).toHaveFocus();
    expect(kept.closest<HTMLElement>(".inspect-list-placed")?.style.gridArea).toBe("1 / 1 / 2 / 2");
    // In the grid's order: before the cards that came near.
    expect(mounted()[0]).toBe(`${entries[0]?.face?.name ?? ""}×1`);

    act(() => {
      first.blur();
    });
    expect(
      document.querySelector(`[data-entry-key="${must(entries[0], "the first entry").key}"]`),
    ).toBeNull();
  });

  it("draws every card where the page has no layout to read, as the jsdom of every other test has none", () => {
    layout.shape = null;
    const entries = libraryEntries(vi.fn());
    render(renderSheet(entries, vi.fn()));
    expect(mounted()).toEqual(expected(entries, 0, entries.length));
    expect(document.querySelector(".inspect-list-grid--virtual")).toBeNull();
  });
});

describe("#8626 the pile sheet faces only its mounted rows", () => {
  it("a scroll faces newly mounted rows without stale faces, bounded by the new window", () => {
    // Sixty faceless rows over a lazy source; `faceAt` counts the faces the sheet builds.
    const specs = [...IDS.slice(0, 59).map((defId) => ({ defId })), { defId: must(IDS[0], "the first id") }];
    const descriptors: CardListDescriptor[] = specs.map((_, at) => ({ key: `pile-${String(at)}` }));
    const names = new Map(descriptors.map((descriptor, at) => [descriptor.key, face(must(specs[at], "the spec").defId).name]));
    let builds = 0;
    const source: CardListSource = {
      descriptors,
      faceAt: (at) => {
        const spec = specs[at];
        if (spec === undefined) return null;
        builds += 1;
        return face(spec.defId);
      },
      view: baseView(),
      lookup,
    };
    render(
      <CatalogContext.Provider value={lookup}>
        <CardListSheet title="Your library" source={source} order="Order hidden" onClose={vi.fn()} />
      </CatalogContext.Provider>,
    );
    // The mount faced its rows; what the scroll below builds is what this test counts.
    builds = 0;

    const band = { top: 2000, bottom: 2600 };
    act(() => {
      scrollTo(band);
    });
    const windowed = mountedAt(poolWindow(descriptors.length, SHAPE, band), descriptors.length, -1, POOL_FIRST_CARDS);
    expect(windowed.length).toBeGreaterThan(0);
    expect(builds).toBeGreaterThan(0);
    expect(builds).toBeLessThanOrEqual(windowed.length);

    // Every mounted tile shows its own entry's face, and the first row has dropped.
    const tiles = [...document.querySelectorAll<HTMLElement>(`[data-testid="${INSPECT_LIST_CARD}"]`)];
    expect(tiles).toHaveLength(windowed.length);
    for (const tile of tiles) {
      const key = tile.getAttribute("data-entry-key");
      expect(key).not.toBeNull();
      expect(tile.dataset.defName).toBe(names.get(key ?? ""));
    }
    expect(document.querySelector('[data-entry-key="pile-0"]')).toBeNull();
    expect(screen.getByTestId(INSPECT_LIST_COUNT)).toHaveTextContent("60 cards");
  });
});
