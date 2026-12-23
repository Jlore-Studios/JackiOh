// #8886: /stats' virtual grid. A browser lays the grid out; here the page's layout is the shape and the view this file
// gives poolWindow.ts's reads, as CardGrid.test.tsx does for the Collection's, so the rows it mounts follow a view that
// a test moves. What a real layout says of the cells' heights is e2e's (component/stats-header.cy.tsx).

import { act, cleanup, fireEvent, render } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { poolWindow, type PoolBand, type PoolShape } from "../game/deckbuilder/poolWindow.ts";
import { VirtualGrid } from "./VirtualGrid.tsx";

const layout = vi.hoisted(() => ({
  shape: null as PoolShape | null,
  band: { top: 0, bottom: 0 } as PoolBand,
}));

vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>()),
  clippingBoxes: () => [],
  readShape: () => layout.shape,
  readBand: () => layout.band,
}));

const SHAPE: PoolShape = { columns: 4, rowHeight: 300, rowGap: 14, paddingTop: 0 };
const KEYS = Array.from({ length: 300 }, (_, index) => `c-${String(index)}`);
const TOP: PoolBand = { top: 0, bottom: 800 };

function grid({
  keys = KEYS,
  plain = false,
  holdOpen = false,
  figures = "",
}: { keys?: readonly string[]; plain?: boolean; holdOpen?: boolean; figures?: string } = {}): ReactElement {
  return (
    <>
      <VirtualGrid
        keys={keys}
        testid="grid"
        plain={plain}
        ranges={false}
        holdOpen={holdOpen}
        figures={figures}
        dataOf={(at) => ({ "data-card-id": keys[at] })}
        render={(at) => (
          <button type="button" data-testid={`card-${keys[at] ?? ""}`}>
            {keys[at]}
          </button>
        )}
      />
      <button type="button" data-testid="elsewhere">
        elsewhere
      </button>
    </>
  );
}

function mounted(container: HTMLElement): string[] {
  return [...container.querySelectorAll<HTMLElement>("li[data-card-id]")].map((cell) => cell.dataset.cardId ?? "");
}

function rows(first: number, last: number): string[] {
  return KEYS.slice(first * SHAPE.columns, (last + 1) * SHAPE.columns);
}

function scrollTo(list: HTMLElement, band: PoolBand): void {
  layout.band = band;
  act(() => {
    fireEvent.scroll(list);
  });
}

const DEEP: PoolBand = { top: 9000, bottom: 9800 };

beforeEach(() => {
  layout.shape = SHAPE;
  layout.band = TOP;
});

afterEach(() => {
  cleanup();
});

describe("#8886 the statistics grid mounts the rows near the view", () => {
  it("#8886 300 cards mount only the rows near the view, under tracks that hold every row", () => {
    const { container, getByTestId } = render(grid());
    const reach = poolWindow(KEYS.length, SHAPE, TOP);

    expect(mounted(container)).toEqual(rows(reach.firstRow, reach.lastRow));
    expect(mounted(container).length).toBeLessThan(KEYS.length / 4);
    const list = getByTestId("grid");
    expect(list).toHaveClass("stats-grid", "stats-grid--virtual");
    expect(list.style.gridTemplateRows).toBe("repeat(75, 300px)");
    const cells = [...list.querySelectorAll<HTMLElement>("li")];
    expect(cells.slice(0, 5).map((cell) => cell.style.gridArea)).toEqual([
      "1 / 1 / 2 / 2",
      "1 / 2 / 2 / 3",
      "1 / 3 / 2 / 4",
      "1 / 4 / 2 / 5",
      "2 / 1 / 3 / 2",
    ]);
    for (const cell of cells) expect(cell).toHaveClass("stats-grid-item", "stats-grid-item--placed");
  });

  it("#8886 a scroll mounts the next rows and leaves the tracks as they are", () => {
    const { container, getByTestId } = render(grid());
    const list = getByTestId("grid");
    const tracks = list.style.gridTemplateRows;

    scrollTo(list, DEEP);
    const reach = poolWindow(KEYS.length, SHAPE, DEEP);
    expect(reach.firstRow).toBeGreaterThan(0);
    expect(mounted(container)).toEqual(rows(reach.firstRow, reach.lastRow));
    expect(list.style.gridTemplateRows).toBe(tracks);

    scrollTo(list, TOP);
    expect(mounted(container)[0]).toBe(KEYS[0]);
  });

  it("#8886 the focused card stays mounted off screen, and while its breakdown is open", () => {
    const { container, getByTestId, queryByTestId, rerender } = render(grid());
    const list = getByTestId("grid");
    const first = getByTestId("card-c-0");
    act(() => {
      first.focus();
    });
    scrollTo(list, DEEP);
    expect(getByTestId("card-c-0")).toBe(first);
    expect(first).toHaveFocus();
    expect(first.closest("li")?.style.gridArea).toBe("1 / 1 / 2 / 2");
    expect(mounted(container)[0]).toBe("c-0");

    // Its breakdown opens and takes the focus: the card it came from stays, to have the focus back.
    rerender(grid({ holdOpen: true }));
    act(() => {
      getByTestId("elsewhere").focus();
    });
    scrollTo(list, { top: 12_000, bottom: 12_800 });
    expect(getByTestId("card-c-0")).toBe(first);

    rerender(grid());
    act(() => {
      first.focus();
    });
    act(() => {
      getByTestId("elsewhere").focus();
    });
    expect(queryByTestId("card-c-0")).toBeNull();
  });

  it("#8886 a card pressed without taking the focus is held too", () => {
    const { getByTestId } = render(grid());
    const second = getByTestId("card-c-1");
    act(() => {
      fireEvent.click(second);
    });
    expect(second).not.toHaveFocus();
    scrollTo(getByTestId("grid"), DEEP);
    expect(getByTestId("card-c-1")).toBe(second);
  });

  it("#8886 a change of figures reads the row height again", () => {
    const { getByTestId, rerender } = render(grid());
    layout.shape = { ...SHAPE, rowHeight: 340 };
    rerender(grid());
    expect(getByTestId("grid").style.gridTemplateRows).toBe("repeat(75, 300px)");
    rerender(grid({ figures: "ranges" }));
    expect(getByTestId("grid").style.gridTemplateRows).toBe("repeat(75, 340px)");
  });

  it("#8886 plain text, and a page with no layout, draw every card", () => {
    const { container, getByTestId, rerender } = render(grid({ plain: true }));
    expect(mounted(container)).toEqual(KEYS);
    expect(getByTestId("grid")).toHaveClass("stats-grid--plain");
    expect(getByTestId("grid")).not.toHaveClass("stats-grid--virtual");
    for (const cell of container.querySelectorAll("li")) expect(cell).not.toHaveClass("stats-grid-item--placed");

    // Plain text off again: the page is read again, and the grid windows again.
    rerender(grid());
    const reach = poolWindow(KEYS.length, SHAPE, TOP);
    expect(mounted(container)).toEqual(rows(reach.firstRow, reach.lastRow));
    cleanup();

    layout.shape = null;
    const bare = render(grid());
    expect(mounted(bare.container)).toEqual(KEYS);
    expect(bare.getByTestId("grid")).not.toHaveClass("stats-grid--virtual");
  });
});
