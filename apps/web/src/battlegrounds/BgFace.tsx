// Which face a Battlegrounds card draws: its back when hidden from the viewer, else its table portrait or the whole card.

import type { ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { CardBack } from "../cards/CardBack.tsx";
import { CardFace, type FaceModel } from "../cards/index.ts";
import { TableFace } from "./TableFace.tsx";

type BgFaceProps = {
  card: BgCardView;
  /** Null for a Trap hidden from the viewer. */
  face: FaceModel | null;
  table: boolean;
  /** For sale: its table portrait wears no look. */
  sold: boolean;
  /** The card back of the seat it is drawn for. */
  back: string;
};

export function BgFace({ card, face, table, sold, back }: BgFaceProps): ReactElement {
  if (face === null) return <CardBack back={back} />;
  return table ? <TableFace card={card} face={face} sold={sold} /> : <CardFace face={face} />;
}
