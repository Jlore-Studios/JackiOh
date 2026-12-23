// #8886: /stats' Grid views of the whole catalog (the Cards tab's, and the Experimental tab's Running and Versions),
// virtual as the Collection's grid is (R3734000): only the rows near the view are mounted, and the rest's height is
// held in the grid's row tracks, so the scrollbar and every card's place are those of the whole list. The arithmetic
// and the reads of the page are the pool's (`game/deckbuilder/poolWindow.ts`, `usePoolWindow.ts`). Every cell of a
// view is one height (stats.css reserves each figure's tallest case). A page with no layout (a test's jsdom) draws
// every card, and so does Plain text, whose cells are of uneven height. The card that has focus, or opened the
// drill-down, stays mounted where the view has scrolled from it, so the focus has somewhere to come back to.

import { useEffect, useRef, useState, type ReactElement, type ReactNode } from "react";

import { POOL_FIRST_CARDS, mountedAt, poolCell, poolRowTracks } from "../game/deckbuilder/poolWindow.ts";
import { usePoolWindow } from "../game/deckbuilder/usePoolWindow.ts";

const CELL = ".stats-grid-item";

function keyIn(target: EventTarget): string | null {
  const cell = target instanceof Element ? target.closest<HTMLElement>("li[data-key]") : null;
  return cell?.dataset.key ?? null;
}

export function VirtualGrid({
  keys,
  dataOf,
  render,
  plain,
  ranges,
  holdOpen,
  figures,
  testid,
  labeledBy,
  onDrawn,
}: {
  /** One for each card, in order, no two alike. */
  keys: readonly string[];
  /** The `data-` attributes of the cell at a position. */
  dataOf: (at: number) => Record<string, string | undefined>;
  /** What the cell at a position holds. */
  render: (at: number) => ReactNode;
  plain: boolean;
  /** Whether the figures show their ranges, which each then keeps a line for (stats.css). */
  ranges: boolean;
  /** Whether a drill-down is open over the grid: it has the focus, and the card it came from is still held. */
  holdOpen: boolean;
  /** Changes whenever the figures under a card may change height, which the row height is then read again for. */
  figures: string;
  testid: string;
  labeledBy?: string;
  /** Called with the list each time the mounted cards change once the page is read, and its cleanup before the next. */
  onDrawn?: (list: HTMLElement) => (() => void) | undefined;
}): ReactElement {
  const list = useRef<HTMLUListElement>(null);
  // Plain text is not windowed, so the hook is given no cards, and reads the page again once it is.
  const view = usePoolWindow(list, plain ? 0 : keys.length, CELL, figures);
  const [held, setHeld] = useState<string | null>(null);

  const rows = plain || view === null || view === "all" ? null : view;
  const mounted = mountedAt(plain ? "all" : view, keys.length, held === null ? -1 : keys.indexOf(held), POOL_FIRST_CARDS);
  const drawn = mounted.map((at) => keys[at]).join("\n");

  // The first render's cards are drawn before the page is read, and may be more than are near the view.
  const settled = plain || view !== null;
  useEffect(() => {
    if (onDrawn === undefined || !settled || list.current === null) return undefined;
    return onDrawn(list.current);
  }, [onDrawn, drawn, settled]);

  return (
    <ul
      ref={list}
      className={`stats-grid${plain ? " stats-grid--plain" : ""}${ranges ? " stats-grid--ranges" : ""}${rows === null ? "" : " stats-grid--virtual"}`}
      data-testid={testid}
      aria-labelledby={labeledBy}
      style={rows === null ? undefined : { gridTemplateRows: poolRowTracks(keys.length, rows) }}
      onFocus={(event) => {
        setHeld(keyIn(event.target));
      }}
      onClickCapture={(event) => {
        // A click does not focus a button in every browser, and the card it opens is held all the same.
        setHeld(keyIn(event.target));
      }}
      onBlur={(event) => {
        if (holdOpen) return;
        if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) setHeld(null);
      }}
    >
      {mounted.map((at) => {
        const key = keys[at];
        if (key === undefined) return null;
        return (
          <li
            key={key}
            {...dataOf(at)}
            className={rows === null ? "stats-grid-item" : "stats-grid-item stats-grid-item--placed"}
            data-key={key}
            style={rows === null ? undefined : { gridArea: poolCell(at, rows.columns) }}
          >
            {render(at)}
          </li>
        );
      })}
    </ul>
  );
}
