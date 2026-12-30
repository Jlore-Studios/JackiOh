// What happened in the shop is read from the views before and after it.

import { describe, expect, it } from "vitest";

import type { BgCardView, BgView } from "@jackioh/run";

import { card, shopView } from "../test/fixtures.ts";
import { onShopEvent, shopEvents, tellShopEvents, type ShopEvent } from "./events.ts";

const STEVEN = "bg-spikey-steven";
const TRAINER = "bg-personal-trainer";

type Own = BgView["own"];
const base = shopView();
const lanes = (...cards: BgCardView[]): (BgCardView | null)[] => [...cards, ...Array.from<null>({ length: 5 - cards.length }).fill(null)];

function view({ units = [], spell = null, ...own }: Partial<Own> & { units?: BgCardView[]; spell?: BgCardView | null } = {}): BgView {
  return { ...base, own: { ...base.own, hand: [], board: lanes(), backrow: lanes(), gold: 5, shop: { ...base.own.shop, units, spell, backrow: null }, ...own } };
}
const kinds = (before: BgView | null, next: BgView): string[] => shopEvents(before, next).map(({ type }) => type);

describe("R9950000 the shop's events", () => {
  const [wanted, other, fresh] = [card(STEVEN, { gold: 3 }), card(TRAINER, { gold: 3 }), card(TRAINER, { gold: 3 })];

  it("R9950000 a purchase is one, and a refresh is not a purchase", () => {
    expect(shopEvents(view({ units: [wanted, other] }), view({ units: [other], hand: [wanted], gold: 2 }))).toEqual([{ type: "buy", card: wanted }]);
    expect(kinds(view({ units: [wanted, other] }), view({ units: [fresh], gold: 4 }))).toEqual(["refresh"]);
  });

  it("R9950000 a card played, cast and sold are three different things", () => {
    const [unit, coin] = [card(STEVEN, { sells: true }), card("bg-the-coin")];
    expect(shopEvents(view({ hand: [unit] }), view({ board: lanes(unit) }))).toEqual([{ type: "play", card: unit, uid: unit.uid }]);
    expect(shopEvents(view({ hand: [coin] }), view({ gold: 6 }))).toEqual([{ type: "play", card: coin }]);
    for (const from of [{ hand: [unit] }, { board: lanes(unit) }]) {
      expect(shopEvents(view(from), view({ gold: 6 }))).toEqual([{ type: "sell", card: unit, gold: unit.gold }]);
    }
  });

  it("R9950000 a card Equipped is played, not sold", () => {
    const [worn, host] = [card("bg-sentient-cat-ears", { sells: true }), card(STEVEN)];
    const after = view({ board: lanes({ ...host, worn: ["bg-sentient-cat-ears"] }) });
    expect(kinds(view({ hand: [worn], board: lanes(host) }), { ...after, own: { ...after.own, gold: 6 } })).toEqual(["play"]);
  });

  it("R9965003 a Unit eaten out of the shop goes to the one that ate it, and is not bought, sold or refreshed", () => {
    const [beast, spell] = [card("bg-a-wee-whelp", { attack: 3, health: 2 }), card("bg-the-coin")];
    const fed = { ...beast, attack: beast.attack + wanted.attack, health: beast.health + wanted.health };
    const before = view({ units: [wanted, other], hand: [spell], board: lanes(beast) });
    expect(shopEvents(before, view({ units: [other], board: lanes(fed) }))).toEqual([
      { type: "play", card: spell },
      { type: "eat", card: wanted, by: beast.uid },
    ]);
    // What a trade takes off the table is in the pick it makes.
    expect(kinds(before, view({ units: [other], board: lanes(beast), finds: [{ options: [wanted] }] }))).toEqual(["play"]);
  });

  it("R9950000 freeze, tier up and a triple each say so, the copies being neither sold nor played", () => {
    const shut = view();
    expect(shopEvents(shut, { ...shut, own: { ...shut.own, shop: { ...shut.own.shop, frozen: true } } })).toEqual([{ type: "freeze", on: true }]);
    const higher = { ...shut, seats: shut.seats.map((seat) => (seat.seat === shut.seat ? { ...seat, tier: seat.tier + 1 } : seat)) };
    expect(shopEvents(shut, higher)).toEqual([{ type: "tierUp", tier: 2 }]);
    const [one, two, made] = [card(STEVEN, { sells: true }), card(STEVEN, { sells: true }), card(STEVEN, { radiant: true })];
    expect(shopEvents(view({ units: [wanted], hand: [one], board: lanes(two) }), view({ hand: [made], gold: 2 }))).toEqual([
      { type: "buy", card: wanted },
      { type: "triple", card: made },
    ]);
  });

  it("R9950000 a round's first view opens the shop, and a view that changes nothing says nothing", () => {
    const shop = view({ units: [wanted] });
    expect(shopEvents(null, shop)).toEqual([{ type: "open", round: shop.round }]);
    expect(kinds({ ...shop, round: shop.round - 1 }, shop)).toEqual(["open"]);
    expect(kinds(shop, view({ units: [wanted] }))).toEqual([]);
    expect(kinds(shop, { ...shop, phase: "combat" })).toEqual([]);
  });

  it("R9950000 a listener hears each once, until it stops", () => {
    const heard: ShopEvent[] = [];
    const stop = onShopEvent((event) => heard.push(event));
    tellShopEvents([{ type: "refresh" }], base);
    stop();
    tellShopEvents([{ type: "refresh" }], base);
    expect(heard).toEqual([{ type: "refresh" }]);
  });
});
