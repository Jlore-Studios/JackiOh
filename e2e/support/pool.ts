// The card pool of the Almanac (#2334) and of the deck editor (#7190) mounts only the rows near the view
// (PoolGrid's `virtual`, apps/web/src/game/deckbuilder/poolWindow.ts), so a card far down the pool has no
// `card-pool-<id>` until the pool is scrolled to it. A spec reaches one card with `revealPoolCard` and checks
// every card with `eachPoolCard`, both by scrolling, never by the search box: the editor keeps its search
// on the device (savedBrowse.ts), and a reload would bring it back. Functions, not commands, so the
// component specs (which do not load commands.ts) use them too.
//
// The box that scrolls the pool depends on the screen: the pool itself from 601 px wide and 501 px tall,
// `.ws-layout` on a phone (R1581000), the page under 501 px tall. Each helper finds it, and judges what is
// in view as the app does (poolWindow.ts's `clippingBoxes` and `readBand`): what the window and every box
// that clips the pool leave of it.

import { CARD_POOL, DB_RESULT_COUNT } from "../../apps/web/src/game/deckbuilder/testids.ts";
import { poolCardId, ts } from "./testids.ts";

/** Screen pixels from the window's top, or pixels from the pool's first row (`rowsBand`). */
type Band = { top: number; bottom: number };

/** Slack for a fractional pixel of layout. */
const EDGE_PX = 1;

function windowOf(pool: HTMLElement): Window {
  const view = pool.ownerDocument.defaultView;
  if (view === null) throw new Error("the pool is in no window");
  return view;
}

/** The pool and what holds it that clip it (poolWindow.ts's `clippingBoxes`). */
function clippingBoxes(pool: HTMLElement): HTMLElement[] {
  const view = windowOf(pool);
  const boxes: HTMLElement[] = [];
  for (let box: HTMLElement | null = pool; box !== null && box !== pool.ownerDocument.body; box = box.parentElement) {
    if (view.getComputedStyle(box).overflowY !== "visible") boxes.push(box);
  }
  return boxes;
}

/** The nearest box at or above the pool that scrolls it; the page's own when none does. */
function scrollerOf(pool: HTMLElement): Element {
  const view = windowOf(pool);
  for (const box of clippingBoxes(pool)) {
    const overflow = view.getComputedStyle(box).overflowY;
    if ((overflow === "auto" || overflow === "scroll") && box.scrollHeight > box.clientHeight + EDGE_PX) return box;
  }
  return pool.ownerDocument.scrollingElement ?? pool.ownerDocument.documentElement;
}

/** The pool's rows on the screen, from the first row's top to the last row's bottom, scrolled out of view or not. */
function rowsBox(pool: HTMLElement): Band {
  const style = windowOf(pool).getComputedStyle(pool);
  const paddingTop = Number.parseFloat(style.paddingTop) || 0;
  const paddingBottom = Number.parseFloat(style.paddingBottom) || 0;
  const top = pool.getBoundingClientRect().top + pool.clientTop + paddingTop - pool.scrollTop;
  return { top, bottom: top + pool.scrollHeight - paddingTop - paddingBottom };
}

/** The part of the pool's rows in view, on the screen: what the window and every box that clips the pool leave. */
function viewBand(pool: HTMLElement): Band {
  const rows = rowsBox(pool);
  let top = Math.max(rows.top, 0);
  let bottom = Math.min(rows.bottom, windowOf(pool).innerHeight);
  for (const box of clippingBoxes(pool)) {
    const edge = box.getBoundingClientRect().top + box.clientTop;
    top = Math.max(top, edge);
    bottom = Math.min(bottom, edge + box.clientHeight);
  }
  return { top, bottom: Math.max(top, bottom) };
}

/** The part of the pool's rows in view, in pixels from the first row's top, and how tall the rows are. */
function rowsBand(pool: HTMLElement): Band & { height: number } {
  const rows = rowsBox(pool);
  const band = viewBand(pool);
  return { top: band.top - rows.top, bottom: band.bottom - rows.top, height: rows.bottom - rows.top };
}

/**
 * The pool's mounted items in order, less the one that has focus: the pool keeps a focused card mounted
 * however far the view scrolls from it (PoolGrid's `held`), so it says nothing of the rows in view.
 */
function placedItems(pool: HTMLElement): HTMLElement[] {
  const focused = pool.ownerDocument.activeElement?.closest(".db-item") ?? null;
  return [...pool.querySelectorAll<HTMLElement>(".db-item")].filter((item) => item !== focused);
}

/** The `.db-card` of every placed item in view, in the grid's order. */
function cardsInView(pool: HTMLElement): HTMLElement[] {
  const band = viewBand(pool);
  return placedItems(pool)
    .filter((item) => {
      const box = item.getBoundingClientRect();
      return box.bottom > band.top + EDGE_PX && box.top < band.bottom - EDGE_PX;
    })
    .flatMap((item) => {
      const card = item.querySelector<HTMLElement>(".db-card");
      return card === null ? [] : [card];
    });
}

/** The pool is windowed, part of it is in view, and the rows in view are mounted: the first placed card starts, and the last ends, at the view's edges. */
function coversView(pool: HTMLElement): boolean {
  if (!pool.classList.contains("db-pool--virtual")) return false;
  const band = viewBand(pool);
  const boxes = placedItems(pool).map((item) => item.getBoundingClientRect());
  return (
    band.bottom - band.top > EDGE_PX &&
    boxes.length > 0 &&
    Math.min(...boxes.map((box) => box.top)) <= band.top + EDGE_PX &&
    Math.max(...boxes.map((box) => box.bottom)) >= band.bottom - EDGE_PX
  );
}

/** Scrolls the pool's scroller so the point `y` pixels below the first row's top is at the top of the view (or as near as the scroller goes). */
function scrollRowsTo(pool: HTMLElement, y: number): void {
  const scroller = scrollerOf(pool);
  const page = scroller === pool.ownerDocument.scrollingElement || scroller === pool.ownerDocument.documentElement;
  const viewTop = page ? 0 : scroller.getBoundingClientRect().top + scroller.clientTop;
  scroller.scrollTop += rowsBox(pool).top + y - viewTop;
}

function poolOf($pool: JQuery<HTMLElement>): HTMLElement {
  const pool = $pool[0];
  if (pool === undefined) throw new Error("no card pool");
  return pool;
}

/** Waits until the pool is windowed and the rows in view are mounted: a pool scrolled, or just mounted, has settled. */
export function poolSettled(options: { timeout?: number } = {}): Cypress.Chainable<JQuery<HTMLElement>> {
  return cy.get(ts(CARD_POOL), options).should(($pool) => {
    expect(coversView(poolOf($pool)), "the pool is windowed and the rows in view are mounted").to.eq(true);
  });
}

type PoolWalk = {
  /**
   * Retried at each stop until it passes, before `check` sees that stop's cards: an assertion on the cards in
   * view (each a `.db-card`), such as their faces being drawn and fitted, which happens only once they near the screen.
   */
  settle?: (cards: HTMLElement[]) => void;
};

/**
 * Scrolls the pool from top to foot a view at a time and calls `check` once on each card (its `.db-card`) at
 * the first stop that shows it. The ids come back in the grid's order, as many as the result count says.
 */
export function eachPoolCard(check: ($card: JQuery<HTMLElement>) => void, walk: PoolWalk = {}): Cypress.Chainable<string[]> {
  const ids: string[] = [];
  const met = new Set<string>();
  const visit = (y: number): void => {
    cy.get(ts(CARD_POOL), { log: false }).then(($pool) => {
      scrollRowsTo(poolOf($pool), y);
    });
    cy.get(ts(CARD_POOL), { log: false }).should(($pool) => {
      const pool = poolOf($pool);
      expect(coversView(pool), `the rows in view ${String(Math.round(y))} px down the pool are mounted`).to.eq(true);
      walk.settle?.(cardsInView(pool));
    });
    cy.get(ts(CARD_POOL), { log: false }).then(($pool) => {
      const pool = poolOf($pool);
      for (const card of cardsInView(pool)) {
        const id = card.dataset.card ?? "";
        if (met.has(id)) continue;
        met.add(id);
        ids.push(id);
        check(Cypress.$(card));
      }
      const band = rowsBand(pool);
      if (band.bottom >= band.height - EDGE_PX) return;
      expect(band.bottom, `the walk moves down the pool past ${String(Math.round(y))} px`).to.be.greaterThan(y + EDGE_PX);
      visit(band.bottom);
    });
  };
  poolSettled();
  visit(0);
  cy.get(ts(DB_RESULT_COUNT))
    .invoke("attr", "data-count")
    .then((count) => {
      expect(ids.length, "cards met while scrolling the pool through").to.eq(Number(count));
    });
  return cy.then(() => ids);
}

/**
 * Yields the pool's `card-pool-<cardId>`, scrolled into view. A card already mounted is scrolled to at once;
 * any other is sought from the pool's top, a stretch of mounted rows at a time. `timeout` is for the pool to load.
 */
export function revealPoolCard(cardId: string, options: { timeout?: number } = {}): Cypress.Chainable<JQuery<HTMLElement>> {
  const card = ts(poolCardId(cardId));
  const seek = (y: number): void => {
    cy.get(ts(CARD_POOL), { log: false }).then(($pool) => {
      scrollRowsTo(poolOf($pool), y);
    });
    poolSettled().then(($pool) => {
      const pool = poolOf($pool);
      if (pool.querySelector(card) !== null) return;
      const band = rowsBand(pool);
      if (band.bottom >= band.height - EDGE_PX) {
        const count = pool.ownerDocument.querySelector(ts(DB_RESULT_COUNT))?.getAttribute("data-count") ?? "?";
        throw new Error(`${poolCardId(cardId)} is not among the pool's ${count} cards: scrolled from its top to its foot`);
      }
      // Every row from the view's top to the last one mounted has been seen, so the next stop starts there.
      const top = rowsBox(pool).top;
      const mountedEnd = Math.max(...placedItems(pool).map((item) => item.getBoundingClientRect().bottom - top));
      const next = Math.max(band.bottom, mountedEnd);
      expect(next, `the search for ${cardId} moves down the pool past ${String(Math.round(y))} px`).to.be.greaterThan(y + EDGE_PX);
      seek(next);
    });
  };
  poolSettled(options).then(($pool) => {
    if (poolOf($pool).querySelector(card) === null) seek(0);
  });
  return cy.get(card).scrollIntoView();
}
