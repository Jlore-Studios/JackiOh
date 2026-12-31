// A queued move in the player's words, for its place in the strip, its mark's name and the notice of a stopped queue.

import type { PlayerView } from "@jackioh/shared";

import { heroPlayerOfTargetId } from "../game/actions.ts";
import type { CardLookup } from "../game/catalog.ts";
import { cardInView } from "../game/cardInView.ts";
import { listedFace, namedFace } from "../game/faces.ts";
import { heroPlace } from "../game/placeWords.ts";
import { formatNumber, openingSmall, t } from "../i18n/i18n.ts";
import type { Premove, Stop } from "./premoves.ts";

/** A card's name as the board shows it; a card the viewer may not read is "a card". */
function nameIn(lookup: CardLookup | null, view: PlayerView, instanceId: string): string {
  const card = cardInView(view, instanceId);
  return (card === null ? null : listedFace(lookup, view, card)?.name) ?? t("a card");
}

export function premoveLabel(lookup: CardLookup | null, view: PlayerView, body: Premove): string {
  switch (body.type) {
    case "play":
      return t("Play {name}", { name: nameIn(lookup, view, body.instanceId) });
    case "attack": {
      const hero = heroPlayerOfTargetId(view, body.targetId);
      const target = hero === null ? nameIn(lookup, view, body.targetId) : openingSmall(heroPlace(hero === view.viewer ? "you" : "opponent"));
      return t("Attack {target} with {name}", { target, name: nameIn(lookup, view, body.attackerId) });
    }
    case "switchPosition":
      return t("Switch {name}", { name: nameIn(lookup, view, body.instanceId) });
    case "activate":
    case "activatePower":
      return t("Activate {name}", { name: nameIn(lookup, view, body.instanceId) });
    case "trade":
      return t("Trade {name}", { name: nameIn(lookup, view, body.instanceId) });
    case "disenchant":
      return t("Disenchant {name}", { name: nameIn(lookup, view, body.instanceId) });
    case "buy": {
      const defId = view.jlards?.piles.find(({ id }) => id === body.pile)?.defId;
      const radiant = body.radiant === true;
      const name = (defId === undefined ? null : namedFace(lookup, view, { defId, radiant })?.name) ?? t("a card");
      return t("Buy {name}", { name: radiant ? t("Radiant {name}", { name }) : name });
    }
    case "endTurn":
      return t("End turn");
  }
}

/** What stopped the queue, and how much of it was dropped. */
export function stopWords({ n, label, dropped, why }: Stop): string {
  const at = { n: formatNumber(n), move: label };
  const said =
    why.kind === "refused"
      ? t("Queue stopped at move {n}, {move}: {reason}.", { ...at, reason: t(why.reason).replace(/[.。]$/u, "") })
      : why.kind === "question"
        ? t("Queue stopped after move {n}, {move}: a question opened.", at)
        : t("Queue stopped after move {n}, {move}: your turn ended.", at);
  if (dropped === 0) return said;
  const count = { count: formatNumber(dropped) };
  return `${said} ${dropped === 1 ? t("{count} later move was dropped.", count) : t("{count} later moves were dropped.", count)}`;
}
