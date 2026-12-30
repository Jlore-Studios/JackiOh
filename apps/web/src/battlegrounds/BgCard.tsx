// One Battlegrounds card on the table: its face, its price in the shop, and the two ways to it. A press selects it and
// a drag lifts it (BgDrag.tsx finds it by `data-bg-drag`); a hover or a hold reads it whole (R9260002).

import type { ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";

import { CardBack } from "../cards/CardBack.tsx";
import { readerComma } from "../cards/chinese.ts";
import { CardFace, type FaceModel } from "../cards/index.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import { TheirCopy } from "../cards/loadouts.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { usePhonePortrait } from "../game/phoneBar.ts";
import { Coin } from "./Coin.tsx";
import { bgFace, shipWords } from "./face.ts";
import type { Pieces } from "./shop/pieces.ts";
import TableBadges from "./TableBadges.tsx";
import { TableFace } from "./TableFace.tsx";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import { useSeatLoadout } from "./wear.ts";
import "./pieces.css";

/** What a screen reader hears of a face: its name, tier, stats and words. */
export function faceWords(face: FaceModel): string {
  const words = [
    face.name,
    face.radiant ? t("Radiant") : "",
    t("Tier {tier}", { tier: formatNumber(face.tier ?? 0) }),
    face.stats === null
      ? ""
      : t("{attack} Attack, {health} Health", {
          attack: formatNumber(face.stats.attack),
          health: formatNumber(face.stats.health),
        }),
    face.text.full,
  ];
  return words.filter((word) => word !== "").join(readerComma());
}

type BgCardProps = {
  card: BgCardView;
  /** On the table, a portrait; in hand and in a pick, the whole card. */
  table?: boolean;
  /** In the shop: its price is drawn, and a third copy glows. */
  sold?: boolean;
  selected?: boolean;
  /** The viewer's own copy, which wears what their seat does (R9962002); one for sale or on offer wears the default look. */
  own?: boolean;
  /** It may be the target being chosen. */
  legal?: boolean;
  /** Three copies just became it. */
  fused?: boolean;
  /** For a Starship Piece on the board: how many of those a Starship needs stand there. */
  pieces?: Pieces | null;
  testId?: string;
  /** Absent for one that is not lifted. */
  drag?: boolean;
  onPick: () => void;
};

export function BgCard({ card, table = false, sold = false, own = false, selected = false, legal = false, fused = false, pieces = null, testId, drag = true, onPick }: BgCardProps): ReactElement {
  const locale = useLocale();
  const seat = useBattlegrounds().view.seat;
  const wear = useSeatLoadout(own ? seat : null);
  const face = bgFace(card, locale);
  const key = `bg-${testId ?? bgTestid.card(card.uid)}`;
  // #10444: the caller's badge below stands beside the hidden face, never inside it, so the "+n" stays
  // a tab stop (axe `aria-hidden-focus`) while the plain marks stay hidden with the face.
  const portrait = usePhonePortrait();
  const badged = table && face !== null && portrait;
  const inspect = useInspectTrigger(face === null ? null : { key, face }, { touchSheet: true });
  const completes = card.completes === true;
  const kept = sold && card.kept === true;
  const words = [
    face === null ? t("A Trap hidden from you") : faceWords(face),
    sold ? t("{amount} gold", { amount: formatNumber(card.gold) }) : "",
    completes ? t("Makes a Radiant copy") : "",
    kept ? t("In your next shop too") : "",
    pieces === null ? "" : t("{have} of {need} Starship Pieces", { have: formatNumber(pieces.have), need: formatNumber(pieces.need) }),
    pieces?.gained === undefined ? "" : shipWords(pieces.gained),
  ].filter((word) => word !== "");
  return (
    <TheirCopy loadout={wear}>
      <div
        className="bg-card"
        data-testid={testId ?? bgTestid.card(card.uid)}
        data-card={card.id}
        data-uid={testId === undefined ? card.uid : undefined}
        data-table={table ? (face?.type === "Unit" ? "unit" : "card") : undefined}
        data-radiant={card.radiant ? "true" : undefined}
        data-completes={completes ? "true" : undefined}
        data-selected={selected ? "true" : undefined}
        data-legal={legal ? "true" : undefined}
        data-fused={fused ? "true" : undefined}
        data-bg-drag={drag ? String(card.uid) : undefined}
        {...inspect.handlers}
        onClick={(event) => {
          event.stopPropagation();
          onPick();
        }}
        onKeyDown={(event) => {
          if (event.key !== "Enter" && event.key !== " ") return;
          // #10444: a key on the badge's "+n" is that control's, not a pick of the card (Card.tsx
          // keeps its own card action off a key pressed on a control inside it the same way).
          if ((event.target as HTMLElement | null)?.closest?.(".table-badges") != null) return;
          event.preventDefault();
          event.stopPropagation();
          onPick();
        }}
      >
        <span className="bg-card__face" aria-hidden="true">
          {face === null ? <CardBack back={wear.seat.cardBack} /> : table ? <TableFace card={card} face={face} sold={sold} /> : <CardFace face={face} />}
        </span>
        {badged && face !== null ? <TableBadges face={face} /> : null}
        {sold && (
          <span className="bg-price">
            <Coin amount={card.gold} />
          </span>
        )}
        {kept && (
          <span className="bg-kept" aria-hidden="true">
            {t("Kept")}
          </span>
        )}
        {pieces !== null && (
          <span className="bg-pieces" aria-hidden="true" data-whole={pieces.have === pieces.need ? "true" : undefined}>
            {`${formatNumber(pieces.have)}/${formatNumber(pieces.need)}`}
            {pieces.gained !== undefined && <span className="bg-pieces__gained">{`+${formatNumber(pieces.gained.attack)}/+${formatNumber(pieces.gained.health)}`}</span>}
          </span>
        )}
        {/* Over the face, not around it: a name that differs from the text a button holds fails WCAG 2.5.3. */}
        <span
          className="bg-card__press"
          role="button"
          tabIndex={0}
          aria-pressed={selected}
          aria-label={words.join(readerComma())}
        />
      </div>
      {inspect.overlay}
    </TheirCopy>
  );
}

/**
 * A lifted card under the pointer: its face alone, with none of the ids the card left in its place keeps. The viewer's
 * own (`own`) wears what it did there, and one for sale nothing (R9962002).
 */
export function HeldCard({ card, table, own }: { card: BgCardView; table: boolean; own: boolean }): ReactElement {
  const locale = useLocale();
  const seat = useBattlegrounds().view.seat;
  const wear = useSeatLoadout(own ? seat : null);
  const face = bgFace(card, locale);
  // #10444: the drag ghost draws the same portrait path, badge beside the face as on the table.
  // Its "+n" stays a plain mark (`foldOpens={false}`, as the face's): the ghost draws inside
  // `BgDrag`'s `aria-hidden` subtree, which must hold no button (axe `aria-hidden-focus`).
  const portrait = usePhonePortrait();
  const badged = table && face !== null && portrait;
  return (
    <TheirCopy loadout={wear}>
      <div className="bg-card" data-table={table ? (face?.type === "Unit" ? "unit" : "card") : undefined} data-radiant={card.radiant ? "true" : undefined}>
        <span className="bg-card__face">
          {face === null ? <CardBack back={wear.seat.cardBack} /> : table ? <TableFace card={card} face={face} sold={!own} /> : <CardFace face={face} />}
        </span>
        {badged && face !== null ? <TableBadges face={face} foldOpens={false} /> : null}
      </div>
    </TheirCopy>
  );
}

/** A button that reads a card whole: the path to its words with no hover and no hold. */
export function InspectCardButton({ card, own = false, testId = bgTestid.inspect }: { card: BgCardView; own?: boolean; testId?: string }): ReactElement | null {
  const locale = useLocale();
  const seat = useBattlegrounds().view.seat;
  const wear = useSeatLoadout(own ? seat : null);
  const face = bgFace(card, locale);
  const inspect = useInspectTrigger(face === null ? null : { key: `${testId}-${String(card.uid)}`, face }, { hover: false, longPress: false });
  if (face === null) return null;
  return (
    <TheirCopy loadout={wear}>
      <button
        type="button"
        className="button-secondary"
        data-testid={testId}
        aria-label={t("Inspect {name}", { name: face.name })}
        onClick={(event) => {
          inspect.openSheet(event.currentTarget);
        }}
      >
        {t("Inspect")}
      </button>
      {inspect.overlay}
    </TheirCopy>
  );
}
