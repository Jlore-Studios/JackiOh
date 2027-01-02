// The viewer's side of the table: five lanes of Units and the backrow under them, each a place to drop or tap.

import type { ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { DEFAULT_CARD_COSMETICS } from "../../cards/cosmetics.ts";
import LockIcon from "../../game/LockIcon.tsx";
import { ZoneFrame } from "../../game/ZoneFrame.tsx";
import { zonePlace } from "../../game/placeWords.ts";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { STAR_PATH } from "../star.ts";
import { BgCard } from "../BgCard.tsx";
import { tierWords } from "../bgIcons.tsx";
import { bgConstants } from "../content.ts";
import { lightsPlace, planMove, type BgRow } from "../moves.ts";
import { bgTestid } from "../testids.ts";
import { useSeatLoadout } from "../wear.ts";
import { isStarshipPiece } from "../face.ts";
import { piecesOf, type Pieces } from "./pieces.ts";
import { useShop } from "./table.ts";
import "../../game/board.css";
import "../../game/table.css";
import "./lanes.css";

/** The tier that opens a backrow slot. */
function slotTier(lane: number): number {
  return bgConstants().backrowSlots.findIndex((slots) => slots >= lane) + 1;
}

function Place({ on, lane, card, pieces }: { on: BgRow; lane: number; card: BgCardView | null; pieces: Pieces | null }): ReactElement {
  const { view, own, carried, held, lit, make, press } = useShop();
  const locked = on === "backrow" && lane > own.slots;
  const place = zonePlace("you", on, lane);
  const opens = slotTier(lane);
  const glows = held !== null && lightsPlace(view, held, { on, lane });
  return (
    <div className="bg-place" data-bg-drop={`${on}-${String(lane)}`} data-bg-empty={card === null && !locked ? "" : undefined}>
      <ZoneFrame
        testId={bgTestid.zone(on, lane)}
        side="you"
        row={on}
        lane={lane}
        label={locked ? t("{place}, opens at {tier}", { place, tier: tierWords(opens) }) : place}
        locked={locked}
        legal={glows}
        pickable={carried !== null && card === null}
        occupied={card !== null}
        onPick={() => {
          if (carried !== null) make(planMove(view, carried, { on, lane }));
        }}
      >
        {locked && (
          <span className="bg-lock" aria-hidden="true">
            <LockIcon />
            <span className="bg-lock__tier">
              <svg viewBox="-1 -1 2 2">
                <path d={STAR_PATH} />
              </svg>
              {formatNumber(opens)}
            </span>
          </span>
        )}
        {card !== null && (
          <BgCard
            card={card}
            table
            own
            selected={carried?.on === on && carried.card.uid === card.uid}
            legal={glows || lit.includes(card.uid)}
            pieces={isStarshipPiece(card) ? pieces : null}
            onPick={() => {
              press(card);
            }}
          />
        )}
      </ZoneFrame>
    </div>
  );
}

function Row({ on, cards, pieces }: { on: BgRow; cards: readonly (BgCardView | null)[]; pieces: Pieces | null }): ReactElement {
  return (
    <div className="bg-row" data-area={on}>
      {cards.map((card, index) => (
        <Place key={index} on={on} lane={index + 1} card={card} pieces={pieces} />
      ))}
    </div>
  );
}

export function Lanes(): ReactElement {
  useLocale();
  const { view, own, fieldLit } = useShop();
  const { table } = useSeatLoadout(view.seat).seat;
  const pieces = piecesOf(view);
  return (
    <div className="bg-lanes bg-mat" data-table={table === DEFAULT_CARD_COSMETICS.table ? undefined : table} data-bg-drop="side" data-lit={fieldLit ? "true" : undefined}>
      <Row on="units" cards={own.board} pieces={pieces} />
      <Row on="backrow" cards={own.backrow} pieces={pieces} />
    </div>
  );
}
