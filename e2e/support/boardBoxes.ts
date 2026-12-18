// The board's boxes, for the specs that hold the board still while chrome comes and goes (specs 56 and 63, #3868 and
// #7906): `.field`, both seats, both hands and End turn, measured, and compared to within a pixel.

import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";

export type Rect = {
  top: number;
  left: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
};

export type BoardBoxes = {
  field: Rect;
  seatOpponent: Rect;
  seatYou: Rect;
  handOpponent: Rect;
  handYou: Rect;
  endTurn: Rect;
};

export const BOX_KEYS: readonly (keyof BoardBoxes)[] = ["field", "seatOpponent", "seatYou", "handOpponent", "handYou", "endTurn"];

export function toRect(domRect: DOMRect): Rect {
  return {
    top: domRect.top,
    left: domRect.left,
    right: domRect.right,
    bottom: domRect.bottom,
    width: domRect.width,
    height: domRect.height,
  };
}

export function overlaps(a: Rect, b: Rect): boolean {
  return !(a.right <= b.left || a.left >= b.right || a.bottom <= b.top || a.top >= b.bottom);
}

function boxOf(doc: Document, selector: string, name: string): Rect {
  const element = doc.querySelector<HTMLElement>(selector);
  expect(element, `${name} element exists`).to.not.eq(null);
  return toRect(element!.getBoundingClientRect());
}

export function measureBoxes(): Cypress.Chainable<BoardBoxes> {
  return cy.document().then((doc) => ({
    field: boxOf(doc, ".field", "field"),
    seatOpponent: boxOf(doc, ".seat-opponent", "seatOpponent"),
    seatYou: boxOf(doc, ".seat-you", "seatYou"),
    handOpponent: boxOf(doc, ".hand-opponent", "handOpponent"),
    handYou: boxOf(doc, ".hand-you", "handYou"),
    endTurn: boxOf(doc, `[data-testid="${gameTestid.endTurn}"]`, "endTurn"),
  }));
}

export function expectBoxesUnchanged(current: BoardBoxes, baseline: BoardBoxes, context: string): void {
  for (const key of BOX_KEYS) {
    const cur = current[key];
    const base = baseline[key];
    for (const prop of ["top", "left", "width", "height"] as const) {
      expect(
        Math.abs(cur[prop] - base[prop]),
        `${key}.${prop} shifted by > 1px (${context}): baseline=${base[prop]}, current=${cur[prop]}`,
      ).to.be.at.most(1);
    }
  }
}
