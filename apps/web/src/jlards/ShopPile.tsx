// One pile of the shop: a compact card (its art, name and what it is), its price and the copies left. The whole tile is
// one button that buys; hovering or holding it shows the card in full, as elsewhere on the board. A pile the engine
// refuses is greyed and pressing it says the engine's reason (`onRefused`), as a greyed Marketplace lot does.

import { useMemo, type ReactElement } from "react";

import type { ActionBody, PileView } from "@jackioh/shared";

import { CardArt, isInspectKey, useInspectTrigger, type FaceModel } from "../cards/index.ts";
import { readerNameOf } from "../cards/chinese.ts";
import { useCardInfo, type CardInfo } from "../game/catalog.ts";
import { faceModelIn, sameFaceInfo } from "../game/faces.ts";
import { useKept } from "../game/useKept.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { ariaKeyshortcuts, SHORTCUTS } from "../shortcuts/shortcuts.ts";
import { PremoveMarks } from "./Premoves.tsx";
import { jlardsTestid } from "./testids.ts";

export type BuyAction = Extract<ActionBody, { type: "buy" }>;

/** What a Resource or Valor card gives as it is drawn, by the printed value its catalog row keeps it under. */
const GIVEN_BY_TAG = [
  ["Currency", "mana"],
  ["Valor", "valor"],
] as const;

function givenBy(info: CardInfo, radiant: boolean): number | null {
  for (const [tag, key] of GIVEN_BY_TAG) {
    if (!info.tags.includes(tag)) continue;
    const param = info.def?.params?.find((entry) => entry.key === key);
    if (param !== undefined) return radiant ? param.radiant : param.base;
  }
  return null;
}

/** The tile's second line: what a Resource or Valor card gives, a Unit's stats, or the card's type. */
function factOf(info: CardInfo, radiant: boolean): string {
  const given = givenBy(info, radiant);
  if (given !== null) return `+${formatNumber(given)}`;
  if (info.attack !== undefined && info.health !== undefined) return `${formatNumber(info.attack)}/${formatNumber(info.health)}`;
  return t(info.type);
}

function labelOf(pile: PileView, name: string, cost: number): string {
  const left = formatNumber(pile.left);
  return pile.kind === "prophet"
    ? t("Buy {name} for {price} Prophet, {left} left", { name, price: formatNumber(cost), left })
    : t("Buy {name} for {price} mana, {left} left", { name, price: formatNumber(cost), left });
}

export function ShopPile({
  pile,
  radiant,
  waiting,
  short = false,
  listed,
  onBuy,
  onRefused,
}: {
  pile: PileView;
  radiant: boolean;
  /** Not the viewer's turn: every pile is refused, so none is greyed and the shop stays readable to plan by. */
  waiting: boolean;
  /** Listed to be queued, at more than the queue leaves to spend. */
  short?: boolean;
  /** The buy `legal` lists for this face; absent while the engine refuses it or the board is catching up. */
  listed: BuyAction | undefined;
  onBuy: (action: BuyAction) => void;
  onRefused: (reason: string) => void;
}): ReactElement {
  const locale = useLocale();
  const info = useKept(useCardInfo(pile.defId, radiant), sameFaceInfo);
  const face: FaceModel = useMemo(
    () => faceModelIn({ defId: pile.defId, def: info.def, name: info.name, radiant, chinese: false, inPlay: {} }, locale),
    [pile.defId, info, radiant, locale],
  );
  const inspect = useInspectTrigger({ key: jlardsTestid.pile(pile.id), face }, { showLoc: false, keyHint: SHORTCUTS.inspect, clearOf: ".jl-dock" });
  const printed = readerNameOf(pile.defId, info.name, info.def);
  const name = radiant ? t("Radiant {name}", { name: printed }) : printed;
  const price = radiant ? (pile.radiantPrice ?? pile.price) : pile.price;
  const reason = radiant ? pile.radiantReason : pile.reason;
  return (
    <li className="jl-pile" data-kind={pile.kind}>
      <button
        type="button"
        className="jl-pile-buy"
        data-testid={jlardsTestid.pile(pile.id)}
        data-legal={listed === undefined ? "false" : "true"}
        data-refused={reason === undefined || waiting || listed !== undefined ? undefined : "true"}
        data-short={short ? "true" : undefined}
        data-radiant={radiant ? "true" : undefined}
        data-locked={pile.lockedThrough === undefined ? undefined : "true"}
        data-empty={pile.left <= 0 ? "true" : undefined}
        aria-disabled={reason === undefined || listed !== undefined ? undefined : "true"}
        aria-label={labelOf(pile, name, price)}
        aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.inspect)}
        onClick={() => {
          if (listed !== undefined) onBuy(listed);
          else if (reason !== undefined) onRefused(reason);
        }}
        onKeyDown={(event) => {
          if (!isInspectKey(event)) return;
          event.preventDefault();
          inspect.openSheet(event.currentTarget);
        }}
        {...inspect.handlers}
      >
        <span className="jl-pile-art" aria-hidden="true">
          <CardArt defId={pile.defId} radiant={radiant} tags={info.tags} type={info.type} shape="strip" />
        </span>
        <span className="jl-pile-price" data-currency={pile.kind === "prophet" ? "prophet" : "mana"} aria-hidden="true">
          {formatNumber(price)}
        </span>
        <span className="jl-pile-name" aria-hidden="true">
          {printed}
        </span>
        <span className="jl-pile-fact" aria-hidden="true">
          {factOf(info, radiant)}
        </span>
        <span className="jl-pile-left" aria-hidden="true">
          {pile.lockedThrough === undefined ? `×${formatNumber(pile.left)}` : <Icon name="lock" size="sm" />}
        </span>
      </button>
      <PremoveMarks at={jlardsTestid.pile(pile.id)} />
      {inspect.overlay}
    </li>
  );
}
