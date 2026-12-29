// The one line that says what a press does now. Once the first shop is over, what the table's glow says as well is said
// to a screen reader alone.

import type { BgCardView, BgView } from "@jackioh/run";

import { readerComma } from "../../cards/chinese.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { HINTED_ROUNDS } from "../config.ts";
import { bgConstants, bgContent, bgEntry } from "../content.ts";
import { bgFace, entryName, isStarshipPiece } from "../face.ts";
import type { BgAim } from "../moves.ts";
import type { CardSource } from "./table.ts";

/** `drawn` is what the screen shows of it, if anything. */
export type Hint = { text: string; drawn: string | null };

const shown = (text: string): Hint => ({ text, drawn: text });

export function cardName(card: BgCardView): string {
  return bgFace(card)?.name ?? t("Trap");
}

/** What opens the next combat (R9254000), by its entry ids. */
function spellNames(ids: readonly string[]): string {
  const entries = ids.map((id) => bgEntry(id)?.entry).filter((entry) => entry !== undefined);
  return entries.map(entryName).join(readerComma());
}

/** Whether the viewer's hero starts each combat with a Starship, which needs no more pieces (R9264002). */
function startsWithShip(view: BgView): boolean {
  const hero = view.seats[view.seat]?.hero;
  const passives = hero === undefined ? undefined : bgContent().heroes[hero]?.power.passives;
  return passives?.some(({ type }) => type === "starship") === true;
}

/** With nothing chosen: what the next combat holds, or how to begin. */
function standingHint(view: BgView): Hint {
  const { shop, opening, board } = view.own;
  if (opening !== undefined) return shown(t("Your next combat starts with {names}.", { names: spellNames(opening) }));
  const pieces = board.filter((card) => card !== null && isStarshipPiece(card)).length;
  if (!shop.closed && pieces > 0 && !startsWithShip(view)) {
    return shown(
      t("Starship Pieces on your board: {count}. Your Starship needs {least} to launch.", {
        count: formatNumber(pieces),
        least: formatNumber(bgConstants().starshipPieces),
      }),
    );
  }
  // The shop's own row says that it is closed.
  if (shop.closed) return { text: t("The tavern is closed this round."), drawn: null };
  const text = t("Drag a card, or tap it to see what you can do.");
  return { text, drawn: view.round <= HINTED_ROUNDS ? text : null };
}

function chosenHint({ on, card }: CardSource): string {
  const name = cardName(card);
  if (on === "shop") return name;
  if (on !== "hand") return t("{name}: tap another lane to move it.", { name });
  const kind = card.id === undefined ? undefined : bgEntry(card.id)?.kind;
  if (kind === "spell") return name;
  if ((card.hosts?.length ?? 0) > 0) return t("{name}: tap a lane to play it, or a Unit to Equip it to.", { name });
  return kind === "unit" ? t("{name}: tap a lane to play it.", { name }) : t("{name}: tap a backrow lane to set it.", { name });
}

export function hintOf(view: BgView, source: CardSource | null, aim: BgAim | null, targets: readonly number[], fused: BgCardView | undefined): Hint {
  if (aim !== null) {
    const inShop = view.own.shop.units.some((card) => targets.includes(card.uid));
    return shown(inShop ? t("Choose a Unit in the shop.") : t("Choose a Unit."));
  }
  if (fused !== undefined) return shown(t("Your copies became a Radiant {name}.", { name: cardName(fused) }));
  if (source === null) return standingHint(view);
  const text = chosenHint(source);
  return { text, drawn: view.round <= HINTED_ROUNDS ? text : cardName(source.card) };
}
