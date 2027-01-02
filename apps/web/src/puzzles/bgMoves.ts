// A move of a Battlegrounds puzzle's solution in words, from the move and the table it is made on. It reads names and
// decides nothing (rule 7).

import type { BgAction, BgView } from "@jackioh/run";

import { bgConstants, bgContent, bgEntry } from "../battlegrounds/content.ts";
import { entryName } from "../battlegrounds/face.ts";
import { cardName } from "../battlegrounds/shop/hints.ts";
import { zonePlace } from "../game/placeWords.ts";
import { formatNumber, t } from "../i18n/i18n.ts";

/** The card numbered `uid`, wherever it is. */
function nameOf({ own }: BgView, uid: number): string {
  const { shop, hand, board, backrow, finds } = own;
  const cards = [...shop.units, shop.spell, shop.backrow, ...hand, ...board, ...backrow, ...finds.flatMap(({ options }) => options)];
  const card = cards.find((each) => each?.uid === uid);
  return card == null ? "" : cardName(card);
}

/** A place as `BgAction` numbers it: a Unit's lanes go on with the backrow's, another card has only those. */
function placeOf(view: BgView, uid: number, number: number): string {
  const { lanes } = bgConstants();
  const card = [...view.own.hand, ...view.own.board, ...view.own.backrow].find((each) => each?.uid === uid);
  const behind = number > lanes || bgEntry(card?.id ?? "")?.kind === "backrow";
  return zonePlace("you", behind ? "backrow" : "units", number > lanes ? number - lanes : number);
}

export function moveWords(action: BgAction, view: BgView): string {
  switch (action.type) {
    case "buy":
      return t("Buy {name}", { name: nameOf(view, action.uid) });
    case "sell":
      return t("Sell {name}", { name: nameOf(view, action.uid) });
    case "play": {
      const name = nameOf(view, action.uid);
      if (action.target !== undefined) return t("Play {name} on {target}", { name, target: nameOf(view, action.target) });
      if (action.lane === undefined) return t("Play {name}", { name });
      return t("Play {name}: {place}", { name, place: placeOf(view, action.uid, action.lane) });
    }
    case "move":
      return t("Move {name}: {place}", { name: nameOf(view, action.uid), place: placeOf(view, action.uid, action.lane) });
    case "pickFind":
      return t("Pick {name}", { name: nameOf(view, action.uid) });
    case "pickAugment":
    case "swapAugment": {
      const augment = bgContent().augments[action.id];
      return t("Pick {name}", { name: augment === undefined ? "" : t(augment.name) });
    }
    case "heroPower": {
      const hero = bgContent().heroes[view.seats[view.seat]?.hero ?? ""];
      const power = hero === undefined ? "" : t(hero.power.name);
      if (action.target === undefined) return t("Use {power}", { power });
      return t("Use {power} on {target}", { power, target: nameOf(view, action.target) });
    }
    case "pickHero": {
      const hero = bgContent().heroes[action.id];
      return t("Pick {name}", { name: hero === undefined ? "" : entryName(hero) });
    }
    case "tierUp":
      return t("To tier {tier}", { tier: formatNumber(action.tier) });
    case "refresh":
      return t("Refresh");
    case "freeze":
      return t("Freeze");
    case "ready":
      return t("Ready");
    case "concede":
      return t("Leave");
  }
}
