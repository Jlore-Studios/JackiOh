// How far the viewer's Starship is: each Starship Piece on the board counts them towards those one needs (R9945001).

import type { BgView } from "@jackioh/run";

import { bgConstants, bgContent } from "../content.ts";
import { isStarshipPiece } from "../face.ts";

/** `gained` is what the Starship has for good over its pieces (R9965002). */
export type Pieces = { have: number; need: number; gained: BgView["own"]["starship"] };

/** Whether the viewer's hero starts each combat with a Starship, which needs no more pieces (R9264002). */
function startsWithShip(view: BgView): boolean {
  const hero = view.seats[view.seat]?.hero;
  const passives = hero === undefined ? undefined : bgContent().heroes[hero]?.power.passives;
  return passives?.some(({ type }) => type === "starship") === true;
}

/** Null where no Starship Piece stands, or where a Starship comes without them. */
export function piecesOf(view: BgView): Pieces | null {
  const count = [...view.own.board, ...view.own.backrow].filter((card) => card !== null && isStarshipPiece(card)).length;
  if (count === 0 || startsWithShip(view)) return null;
  const need = bgConstants().starshipPieces;
  return { have: Math.min(count, need), need, gained: view.own.starship };
}
