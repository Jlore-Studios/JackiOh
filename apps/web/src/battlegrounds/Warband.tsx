// A finished game's warband: its cards as they last fought, each read whole on a hover or a hold.

import type { ReactElement } from "react";

import type { BgFinishCard } from "@jackioh/run";

import { CardFace } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { useLocale } from "../i18n/i18n.ts";
import { faceWords } from "./BgCard.tsx";
import { bgFace } from "./face.ts";

function PlacedCard({ card, name }: { card: BgFinishCard; name: string }): ReactElement | null {
  const locale = useLocale();
  const face = bgFace(card, locale);
  const inspect = useInspectTrigger(face === null ? null : { key: name, face }, { touchSheet: true });
  if (face === null) return null;
  return (
    <li>
      <span className="bg-card" role="img" aria-label={faceWords(face)} data-card={card.id} {...inspect.handlers}>
        <span className="bg-card__face" aria-hidden="true">
          <CardFace face={face} defaultLooks />
        </span>
      </span>
      {inspect.overlay}
    </li>
  );
}

type Rows = { units: readonly BgFinishCard[]; backrow: readonly BgFinishCard[] };

/** Its two rows as they stood: a Unit of the backrow (R9948000) beside the cards there. */
export function rowsOf({ units, backrow }: Rows): Rows {
  return { units: units.filter((unit) => unit.backrow !== true), backrow: [...units.filter((unit) => unit.backrow === true), ...backrow] };
}

/** One row of it; `of` tells its cards from any other row's on the screen. */
export function WarbandRow({ name, cards, of }: { name: string; cards: readonly BgFinishCard[]; of: string }): ReactElement | null {
  if (cards.length === 0) return null;
  return (
    <ul className="bg-placed__row" aria-label={name}>
      {cards.map((card, index) => (
        <PlacedCard key={index} card={card} name={`${of}-${String(index)}`} />
      ))}
    </ul>
  );
}
