// What is worth a word from the bartender (R9954001), read off the viewer's own view and what it tells of the shop
// (`shop/events.ts`), so they never know more than the player does (§18.10).

import type { BgCardView, BgTribe, BgView } from "@jackioh/run";

import { SHOP_MOTION_MS } from "../config.ts";
import { bgConstants, bgEntry } from "../content.ts";
import type { ShopEvent } from "../shop/events.ts";
import { cardPool } from "./book.ts";
import { BIG_STATS, CHATTER_WAIT_MS, LOW_HEALTH_SHARE, MANY_REFRESHES, PRESSING_WAIT_MS, REMARK_CHANCE, SMALL_STATS, STREAK_STEP } from "./config.ts";

/** What the lines are written for, a pool each. */
export const MOMENTS = [
  "open", "tier", "top", "triple", "refresh", "trap", "field", "three", "big", "small", "human", "felinor", "plagiarized",
  "fleet", "beast", "spell", "play", "joke", "sell", "freeze", "won", "lost", "tied", "streak", "skid", "low", "two", "first",
  "placed", "out", "chat",
] as const;
export type Moment = (typeof MOMENTS)[number];

export type Remark = {
  /** Pools to draw from, the likeliest to fit first: the next where one has nothing left to say. */
  pools: readonly string[];
  chance: number;
  /** Said whatever was said last, and waited for longer. */
  pressing: boolean;
  waitMs: number;
  /** Said once the table has shown what it is about. */
  afterMs?: number;
  /** The last word: its bubble stays. */
  stays?: true;
};

const chatter = (chance: number, ...pools: string[]): Remark => ({ pools, chance, pressing: false, waitMs: CHATTER_WAIT_MS });
const pressing = (chance: number, ...pools: Moment[]): Remark => ({ pools, chance, pressing: true, waitMs: PRESSING_WAIT_MS });

const TRIBE_MOMENT: Readonly<Record<Exclude<BgTribe, "All">, Moment>> = { Human: "human", Felinor: "felinor", Plagiarized: "plagiarized", Fleet: "fleet", Beast: "beast" };

/** Cards that are a joke before anyone says a word. */
export const JOKES: ReadonlySet<string> = new Set([
  "bg-4-mana-7-7", "bg-chosen-by-the-sun", "bg-felinorsvshumans-084", "bg-im-will-be-your-doom", "bg-insurance-fraud", "bg-joggs-box",
  "bg-jelly-bean-crumb", "bg-miss-mrow", "bg-nine-lives-accountant", "bg-normal-grape", "bg-pocket-peptides", "bg-scandalous-top-hat",
  "bg-sheeople", "bg-tubbs", "bg-unan",
]);

export type Mind = {
  /** Whether there is something left to say in this pool. */
  hasLine: (pool: string) => boolean;
  /** 0 to 1. */
  roll: () => number;
};

/** What a game has already had a word on, whatever was said of it. */
export type Told = { refreshes: number; low: boolean; two: boolean };
export const newTold = (): Told => ({ refreshes: 0, low: false, two: false });

/** Every side of a card there is a word for, `play` the least. */
function momentsOf(card: BgCardView): readonly Moment[] {
  const found = card.id === undefined ? null : bgEntry(card.id);
  // Set face down: they saw as much of it as its player did.
  if (found === null) return ["trap"];
  const joke: Moment[] = JOKES.has(found.entry.id) ? ["joke"] : [];
  if (found.kind === "spell") return [...joke, "spell"];
  if (found.kind === "backrow") return [...joke, found.entry.kind === "fieldSpell" ? "field" : "trap"];
  const { attack, health, tribes = [] } = found.entry;
  const size: Moment[] = attack + health >= BIG_STATS ? ["big"] : attack + health <= SMALL_STATS ? ["small"] : [];
  // One of every tribe is a word on none.
  const kin = tribes.length > 2 ? [] : tribes.flatMap((tribe) => (tribe === "All" ? [] : [TRIBE_MOMENT[tribe]]));
  return [...joke, ...size, ...kin, "play"];
}

function onPlay(card: BgCardView, view: BgView, { hasLine, roll }: Mind): Remark {
  const { id } = card;
  if (id !== undefined && bgEntry(id)?.kind === "backrow" && view.own.backrow.filter((other) => other?.id === id).length >= 3) {
    return chatter(REMARK_CHANCE.three, "three");
  }
  if (id !== undefined && hasLine(cardPool(id))) return chatter(REMARK_CHANCE.named, cardPool(id));
  const moments = momentsOf(card);
  const first = Math.floor(roll() * moments.length);
  return chatter(REMARK_CHANCE.play, ...moments.slice(first), ...moments.slice(0, first));
}

/** As a round's shop opens: what matters most, else the fight just fought, else nothing in particular. */
function onOpening(view: BgView, told: Told): readonly Remark[] {
  told.refreshes = 0;
  if (view.round === 1) return [pressing(1, "open")];
  const seat = view.seats[view.seat];
  if (seat === undefined) return [];
  if (!told.two && view.seats.filter(({ place }) => place === null).length === 2) {
    told.two = true;
    return [pressing(1, "two")];
  }
  if (!told.low && seat.health + seat.armor <= bgConstants().heroHealth * LOW_HEALTH_SHARE) {
    told.low = true;
    return [pressing(1, "low")];
  }
  const chat = chatter(REMARK_CHANCE.chat, "chat");
  const last = seat.results.findLast(({ round }) => round === view.round - 1);
  if (last === undefined) return [chat];
  const run = seat.streak !== 0 && seat.streak % STREAK_STEP === 0;
  return [pressing(REMARK_CHANCE.result, ...(run ? [seat.streak > 0 ? ("streak" as const) : ("skid" as const)] : []), last.outcome), chat];
}

/** What to say of `event`, the first of them whose chance comes up. */
export function remarksOn(event: ShopEvent, view: BgView, told: Told, mind: Mind): readonly Remark[] {
  switch (event.type) {
    case "open":
      return onOpening(view, told);
    case "play":
      return [onPlay(event.card, view, mind)];
    case "sell":
      return [chatter(REMARK_CHANCE.sell, "sell")];
    case "refresh":
      told.refreshes += 1;
      return told.refreshes === MANY_REFRESHES ? [chatter(REMARK_CHANCE.refresh, "refresh")] : [];
    case "freeze":
      return event.on ? [chatter(REMARK_CHANCE.freeze, "freeze")] : [];
    case "tierUp":
      return [{ ...(event.tier >= bgConstants().tierMax ? pressing(1, "top") : pressing(REMARK_CHANCE.tier, "tier")), afterMs: SHOP_MOTION_MS.star }];
    case "triple":
      return [{ ...pressing(1, "triple"), afterMs: SHOP_MOTION_MS.gather + SHOP_MOTION_MS.shine }];
    case "buy":
    case "eat":
      return [];
  }
}

/** As the viewer's game ends. */
export function farewell(place: number): Remark {
  return { ...pressing(1, place === 1 ? "first" : place <= bgConstants().topPlaces ? "placed" : "out"), stays: true };
}
