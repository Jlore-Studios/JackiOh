// The one line that says what a press does now. Once the first shop is over, what the table's glow says as well is said
// to a screen reader alone.

import type { BgCardView, BgView } from "@jackioh/run";

import { readerComma } from "../../cards/chinese.ts";
import { t } from "../../i18n/i18n.ts";
import { HINTED_ROUNDS } from "../config.ts";
import { bgEntry } from "../content.ts";
import { bgFace, entryName } from "../face.ts";
import { type BgAim, takesBehind } from "../moves.ts";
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

/** With nothing chosen: what the next combat holds, or how to begin. */
function standingHint(view: BgView): Hint {
  const { shop, opening } = view.own;
  if (opening !== undefined) return shown(t("Your next combat starts with {names}.", { names: spellNames(opening) }));
  // The shop's own row says that it is closed.
  if (shop.closed) return { text: t("The tavern is closed this round."), drawn: null };
  const text = t("Drag a card, or tap it to see what you can do.");
  return { text, drawn: view.round <= HINTED_ROUNDS ? text : null };
}

function chosenHint(view: BgView, { on, card }: CardSource): string {
  const name = cardName(card);
  if (on === "shop") return name;
  if (on !== "hand") return t("{name}: tap another lane to move it.", { name });
  const kind = card.id === undefined ? undefined : bgEntry(card.id)?.kind;
  if (kind === "spell") return name;
  if ((card.hosts?.length ?? 0) > 0) return t("{name}: tap a lane to play it, or a Unit to Equip it to.", { name });
  if (takesBehind(view, card)) return t("{name}: tap a lane or a backrow lane to play it.", { name });
  return kind === "unit" ? t("{name}: tap a lane to play it.", { name }) : t("{name}: tap a backrow lane to set it.", { name });
}

export function hintOf(view: BgView, source: CardSource | null, aim: BgAim | null, targets: readonly number[], fused: BgCardView | undefined): Hint {
  if (aim !== null) {
    const inShop = view.own.shop.units.some((card) => targets.includes(card.uid));
    return shown(inShop ? t("Choose a Unit in the shop.") : t("Choose a Unit."));
  }
  if (fused !== undefined) return shown(t("Your copies became a Radiant {name}.", { name: cardName(fused) }));
  if (source === null) return standingHint(view);
  const text = chosenHint(view, source);
  return { text, drawn: view.round <= HINTED_ROUNDS ? text : cardName(source.card) };
}
