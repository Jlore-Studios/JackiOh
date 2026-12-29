// What the shop tells whoever listens (`onShopEvent`), told off the views of a lobby the real module plays.

import { beforeEach, describe, expect, it } from "vitest";

import type { BgAction, BgCardView, BgState, BgView } from "@jackioh/run";

import { battlegrounds } from "../../wasm/index.ts";
import { bgContent } from "../content.ts";
import { card, seenBy, shopView } from "../test/fixtures.ts";
import { shopEvents, type ShopEvent } from "./events.ts";

const types = (events: ShopEvent[]): string[] => events.map((event) => event.type);

/** A first shop with gold enough for all that follows. */
function opened(): BgState {
  const seats = Array.from({ length: 8 }, (_, seat) => ({ name: `Player ${String(seat + 1)}` }));
  let state = answered({ create: { setup: { seed: "sounds", seats } } });
  state = answered({ step: { state, entry: { salt: "s", step: { type: "endPhase" } } } });
  return { ...state, seats: state.seats.map((seat) => ({ ...seat, gold: 100 })) };
}

function answered(call: Parameters<typeof battlegrounds>[0]): BgState {
  const answer = battlegrounds(call);
  if (answer.answer !== "state") throw new Error(JSON.stringify(answer).slice(0, 300));
  return answer.state;
}

let state: BgState;
let salts = 0;

/** What an action of the first seat's is told as. */
function does(action: BgAction): ShopEvent[] {
  const before = seenBy(state, 0);
  state = answered({ step: { state, entry: { salt: String((salts += 1)), step: { type: "act", seat: 0, action } } } });
  return shopEvents(before, seenBy(state, 0));
}

const own = (): BgView["own"] => seenBy(state, 0).own;
const firstOffer = (): BgCardView => {
  const unit = own().shop.units[0];
  if (unit === undefined) throw new Error("an empty shop");
  return unit;
};

beforeEach(() => {
  state = opened();
});

describe("what happened in the shop", () => {
  it("R9967004 tells a buy, a play and a sale, each once and of its own card", () => {
    const { uid } = firstOffer();
    expect(does({ type: "buy", uid })).toMatchObject([{ type: "buy", card: { uid } }]);
    expect(does({ type: "play", uid, lane: 1 })).toMatchObject([{ type: "play", card: { uid } }]);
    expect(does({ type: "sell", uid })).toMatchObject([{ type: "sell", card: { uid } }]);
  });

  it("R9967004 tells a refresh, a freeze, a thaw and a tier up", () => {
    expect(types(does({ type: "refresh", round: 1 }))).toEqual(["refresh"]);
    expect(does({ type: "freeze", on: true })).toEqual([{ type: "freeze", on: true }]);
    expect(does({ type: "freeze", on: false })).toEqual([{ type: "freeze", on: false }]);
    expect(does({ type: "tierUp", tier: 2 })).toMatchObject([{ type: "tierUp", tier: 2 }]);
  });

  it("R9967004 a move, a ready and the same view are nothing, and a new round or another phase before it is only the opening", () => {
    const { uid } = firstOffer();
    does({ type: "buy", uid });
    does({ type: "play", uid, lane: 1 });
    expect(does({ type: "move", uid, lane: 3 })).toEqual([]);
    expect(does({ type: "ready", round: 1, phase: "shop" })).toEqual([]);
    const view = shopView();
    expect(shopEvents(view, view)).toEqual([]);
    expect(types(shopEvents({ ...view, round: 0 }, view))).toEqual(["open"]);
    expect(types(shopEvents({ ...view, phase: "hero" }, view))).toEqual(["open"]);
  });

  it("R9967004 tells a triple with the buy that completed it, and neither as a sale", () => {
    const [id] = Object.keys(bgContent().units);
    if (id === undefined) throw new Error("no units");
    const [held, fielded, third] = [card(id), card(id), card(id, { completes: true })];
    const base = shopView();
    const board = [fielded, ...base.own.board.slice(1)];
    const shop = { ...base.own.shop, units: [third] };
    const before = { ...base, own: { ...base.own, hand: [held], board, shop } };
    const after = {
      ...base,
      own: { ...base.own, hand: [card(id, { radiant: true })], board: base.own.board.map(() => null), shop: { ...shop, units: [] } },
    };
    expect(types(shopEvents(before, after))).toEqual(["buy", "triple"]);
  });

  it("R9967004 tells a Trap armed unseen by its place alone (§18.10)", () => {
    const base = shopView();
    const { id: _hidden, ...trap } = card("battlegrounds-061");
    const before = { ...base, own: { ...base.own, hand: [trap] } };
    const after = { ...base, own: { ...base.own, hand: [], backrow: [trap, ...base.own.backrow.slice(1)] } };
    const [event] = shopEvents(before, after);
    expect(event).toEqual({ type: "play", card: trap, uid: trap.uid });
  });

  it("R9967004 a tavern spell cast is a play, and what a hero power takes is no sale", () => {
    const [spell] = Object.keys(bgContent().spells);
    if (spell === undefined) throw new Error("no spells");
    const base = shopView();
    const before = { ...base, own: { ...base.own, hand: [card(spell)] } };
    expect(types(shopEvents(before, { ...base, own: { ...base.own, hand: [] } }))).toEqual(["play"]);
    const [unit] = Object.keys(bgContent().units);
    const fielded = { ...base, own: { ...base.own, board: [card(unit ?? ""), ...base.own.board.slice(1)] } };
    const spent = { ...base, own: { ...base.own, powerUses: base.own.powerUses + 1 } };
    expect(shopEvents(fielded, spent)).toEqual([]);
  });
});
