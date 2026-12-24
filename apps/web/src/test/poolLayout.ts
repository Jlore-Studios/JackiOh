// A pretend layout for a virtual pool grid (#2334) under jsdom, which lays out nothing: without one the
// grid mounts every card, about 1,500 in the Almanac (#8960). A test file mocks the grid's reads of the
// page with it, its `vi.mock` factory importing this module:
//
//   vi.mock("../game/deckbuilder/poolWindow.ts", async (importOriginal) => {
//     const { mockedPoolWindow } = await import("../test/poolLayout.ts");
//     return mockedPoolWindow(await importOriginal<typeof import("../game/deckbuilder/poolWindow.ts")>());
//   });
//
// Only types of poolWindow.ts are imported here: a runtime import would load the module being mocked.

import { fireEvent } from "@testing-library/react";

import type * as PoolWindowModule from "../game/deckbuilder/poolWindow.ts";
import type { PoolBand, PoolShape } from "../game/deckbuilder/poolWindow.ts";

const SHAPE: PoolShape = { columns: 6, rowHeight: 250, rowGap: 10, paddingTop: 10 };
const BAND: PoolBand = { top: 0, bottom: 520 };

/** What the page says of the grid's layout. A null shape is a page with no layout: every card is mounted. */
export const layout: { shape: PoolShape | null; band: PoolBand } = { shape: SHAPE, band: BAND };

export function mockedPoolWindow(real: typeof PoolWindowModule): typeof PoolWindowModule {
  return { ...real, clippingBoxes: () => [], readShape: () => layout.shape, readBand: () => layout.band };
}

// A grid already up reads the shape again only on a resize or a change of its count, so each switch fires a resize.

/** The rows near the top of the pool, as a player's screen shows them. */
export function screenful(): void {
  layout.shape = SHAPE;
  layout.band = BAND;
  fireEvent.resize(window);
}

/** Every card the filters keep, however many. */
export function wholeGrid(): void {
  layout.shape = null;
  fireEvent.resize(window);
}
