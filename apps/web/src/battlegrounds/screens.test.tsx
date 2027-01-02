// Battlegrounds' screens on a store a test holds: every action by a drag and by a tap, what a refusal says, and the
// picks. The rules are the crate's, tested there; here an action asked for is the whole answer.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView, BgView } from "@jackioh/run";

import { formatClock } from "../game/Clock.tsx";
import { DRAG_THRESHOLD_PX } from "../game/drag/model.ts";
import { resetLocaleForTests, setLocaleForTests } from "../i18n/i18n.ts";
import { expectEmptyState } from "../test/empty.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { FUSED_SHOWN_MS } from "./config.ts";
import { bgConstants, bgContent } from "./content.ts";
import { BattlegroundsContext } from "./store.ts";
import { card, fightFrom, fightWhere, shopView, testStore, type TestStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";
import { WatchedShop } from "./WatchedShop.tsx";

const STEVEN = "bg-spikey-steven";
const TRAINER = "bg-personal-trainer";
const COIN = "bg-the-coin";
const FORTIFY = "bg-fortify";
const WELL = "bg-mana-well";
const WHELP = "bg-a-wee-whelp";

type Row = (BgCardView | null)[];
const lanes = (...cards: Row): Row => [...cards, ...Array.from<null>({ length: 5 - cards.length }).fill(null)];

function show(view: BgView): TestStore {
  const store = testStore(view);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

const at = (testId: string): HTMLElement => screen.getByTestId(testId);
/** The button over a card's face. */
const pressOf = (uid: number): HTMLElement => within(at(bgTestid.card(uid))).getByRole("button");
const tap = (testId: string): void => {
  fireEvent.pointerDown(at(testId), { pointerType: "mouse", pointerId: 1, button: 0 });
  fireEvent.pointerUp(at(testId), { pointerType: "mouse", pointerId: 1, button: 0 });
  fireEvent.click(at(testId));
};

/** Every drop place gets a box of its own, since jsdom lays nothing out; the drag goes to the middle of one. */
function drag(from: string, where: string, kind: "mouse" | "touch" = "mouse"): void {
  const drops = [...document.querySelectorAll<HTMLElement>("[data-bg-drop]")];
  drops.forEach((drop, index) => {
    const top = 100 + index * 100;
    drop.getBoundingClientRect = () => ({ left: 0, right: 90, top, bottom: top + 90, width: 90, height: 90, x: 0, y: top, toJSON: () => ({}) });
  });
  const index = drops.findIndex((drop) => drop.dataset["bgDrop"] === where);
  if (index < 0) throw new Error(`no drop ${where}`);
  const end = { clientX: 45, clientY: 100 + index * 100 + 45 };
  const shared = { pointerType: kind, pointerId: 1, isPrimary: true, button: 0 };
  const source = at(from);
  fireEvent.pointerDown(source, { ...shared, clientX: 45, clientY: 10 });
  fireEvent.pointerMove(source, { ...shared, clientX: 45, clientY: 10 + DRAG_THRESHOLD_PX + 1 });
  fireEvent.pointerMove(source, { ...shared, ...end });
  fireEvent.pointerUp(source, { ...shared, ...end });
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetLocaleForTests();
});

describe("the hero pick", () => {
  it("offers each hero with its power, its price and its Armor, and picks one", () => {
    const heroOffer = ["bg-hero-gary", "bg-hero-ky"];
    const store = show({ ...shopView({ heroOffer }), phase: "hero", round: 0, seats: shopView().seats.map(({ hero: _hero, ...seat }) => seat) });
    const hero = bgContent().heroes["bg-hero-gary"];
    const pick = at(bgTestid.heroPick);
    expect(within(pick).getByText(hero?.power.name ?? "?")).toBeTruthy();
    expect(within(pick).getByText(hero?.power.text ?? "?")).toBeTruthy();
    const offer = at(bgTestid.hero("bg-hero-gary")).closest("li");
    expect(offer?.textContent).toContain(`${String(hero?.armor)} Armor`);
    expect(within(pick).getByText("1 gold")).toBeTruthy();
    expect(within(pick).getByText("Passive")).toBeTruthy();
    tap(bgTestid.hero("bg-hero-gary"));
    expect(store.acted).toEqual([{ type: "pickHero", id: "bg-hero-gary" }]);
  });
});

describe("the shop, by drag and by tap", () => {
  const paths = ["tap", "drag"] as const;

  it.each(paths)("buys a card: %s", (path) => {
    const wanted = card(STEVEN, { gold: 3 });
    const store = show(shopView({ shop: { ...shopView().own.shop, units: [wanted] } }));
    if (path === "tap") {
      tap(bgTestid.card(wanted.uid));
      tap(bgTestid.buy);
    } else drag(bgTestid.card(wanted.uid), "side");
    expect(store.acted).toEqual([{ type: "buy", uid: wanted.uid }]);
  });

  it.each(paths)("plays a Unit to a lane: %s", (path) => {
    const held = card(STEVEN);
    const store = show(shopView({ hand: [held], board: lanes() }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      expect(at(bgTestid.zone("units", 2)).dataset["legal"]).toBe("true");
      expect(at(bgTestid.zone("backrow", 1)).dataset["legal"]).toBe("false");
      tap(bgTestid.zone("units", 2));
    } else drag(bgTestid.card(held.uid), "units-2");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 2 }]);
  });

  it.each(paths)("R9948000 plays a Flexible Unit to a lane or to an open backrow slot: %s", (path) => {
    const held = card(WHELP, { flexible: true });
    const store = show(shopView({ hand: [held], board: lanes(), backrow: lanes(), slots: 2 }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      expect(at(bgTestid.hint).textContent).toBe("A Wee Whelp: tap a lane or a backrow lane to play it.");
      const lit = (on: "units" | "backrow", lane: number): string | undefined => at(bgTestid.zone(on, lane)).dataset["legal"];
      expect([lit("units", 1), lit("backrow", 1), lit("backrow", 2), lit("backrow", 3)]).toEqual(["true", "true", "true", "false"]);
      tap(bgTestid.zone("backrow", 2));
    } else drag(bgTestid.card(held.uid), "backrow-2");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 7 }]);
  });

  it("R9948000 lights no slot for a Unit once the backrow has as many as it takes", () => {
    const flexible = (): BgCardView => card(WHELP, { flexible: true });
    const [held, rear] = [flexible(), flexible()];
    show(shopView({ hand: [held], backrow: lanes(rear, flexible()), slots: 5 }));
    const lit = (on: "units" | "backrow", lane: number): string | undefined => at(bgTestid.zone(on, lane)).dataset["legal"];
    tap(bgTestid.card(held.uid));
    expect([lit("units", 1), lit("backrow", 3)]).toEqual(["true", "false"]);
    expect(at(bgTestid.hint).textContent).toBe("A Wee Whelp: tap a lane to play it.");
    tap(bgTestid.card(held.uid));
    tap(bgTestid.card(rear.uid));
    expect(lit("backrow", 3)).toBe("true");
  });

  it("R9948000 asks at once for a place a Unit cannot take, so the refusal comes before a target is chosen", () => {
    const flexible = (): BgCardView => card(WHELP, { flexible: true });
    const front = card(STEVEN);
    const held = card(TRAINER, { flexible: true, targets: [front.uid] });
    const store = show(shopView({ hand: [held], board: lanes(front), backrow: lanes(flexible(), flexible()), slots: 5 }));
    drag(bgTestid.card(held.uid), "backrow-3");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 8 }]);
  });

  it.each(paths)("R9948000 plays a Flexible Unit over a backrow card: %s", (path) => {
    const [held, set] = [card(WHELP, { flexible: true }), card(WELL)];
    const store = show(shopView({ hand: [held], backrow: lanes(set), slots: 1 }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.card(set.uid));
    } else drag(bgTestid.card(held.uid), "backrow-1");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 6 }]);
  });

  it.each(paths)("R9948000 moves a Unit between the rows, and changes places with one behind: %s", (path) => {
    const [whelp, other, rear] = [card(WHELP, { flexible: true }), card(WHELP, { flexible: true }), card(WHELP, { flexible: true })];
    const store = show(shopView({ board: lanes(whelp, other), backrow: lanes(null, rear), slots: 2 }));
    if (path === "tap") {
      tap(bgTestid.card(whelp.uid));
      tap(bgTestid.zone("backrow", 1));
      tap(bgTestid.card(rear.uid));
    } else {
      drag(bgTestid.card(whelp.uid), "backrow-1");
      drag(bgTestid.card(whelp.uid), "backrow-2");
      drag(bgTestid.card(rear.uid), "units-3");
    }
    expect(store.acted).toEqual([
      { type: "move", uid: whelp.uid, lane: 6 },
      { type: "move", uid: whelp.uid, lane: 7 },
      ...(path === "tap" ? [] : [{ type: "move", uid: rear.uid, lane: 3 }]),
    ]);
  });

  it("R9948000 a Cry played behind chooses its Unit in either row", () => {
    const [front, rear] = [card(STEVEN), card(STEVEN)];
    const held = card(TRAINER, { flexible: true, targets: [front.uid, rear.uid] });
    const store = show(shopView({ hand: [held], board: lanes(front), backrow: lanes(rear), slots: 2 }));
    tap(bgTestid.card(held.uid));
    tap(bgTestid.zone("backrow", 2));
    expect(at(bgTestid.hint).textContent).toBe("Choose a Unit.");
    expect(at(bgTestid.card(rear.uid)).dataset["legal"]).toBe("true");
    tap(bgTestid.card(rear.uid));
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 7, target: rear.uid }]);
  });

  it.each(paths)("sets a backrow card: %s", (path) => {
    const held = card(WELL);
    const store = show(shopView({ hand: [held], backrow: lanes(), slots: 2 }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.zone("backrow", 1));
    } else drag(bgTestid.card(held.uid), "backrow-1");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 1 }]);
  });

  it.each([...paths, "keyboard"] as const)("replaces a backrow card: %s", (path) => {
    const [held, set] = [card(WELL), card(WELL)];
    const store = show(shopView({ hand: [held], backrow: lanes(set), slots: 1 }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.card(set.uid));
    } else if (path === "keyboard") {
      fireEvent.keyDown(pressOf(held.uid), { key: "Enter" });
      fireEvent.keyDown(pressOf(set.uid), { key: "Enter" });
    } else drag(bgTestid.card(held.uid), "backrow-1");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 1 }]);
  });

  it.each(paths)("asks for a lane a Unit holds, so the answer says why: %s", (path) => {
    const [held, own] = [card(STEVEN), card(TRAINER)];
    const store = show(shopView({ hand: [held], board: lanes(own) }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.card(own.uid));
    } else drag(bgTestid.card(held.uid), "units-1");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 1 }]);
  });

  it.each(paths)("R9252000 Equips a Unit by playing onto its lane: %s", (path) => {
    const [asleep, own] = [card(STEVEN), card(STEVEN)];
    const held = card("bg-sentient-cat-ears", { hosts: [own.uid] });
    const store = show(shopView({ hand: [held], board: lanes(asleep, own) }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      expect(at(bgTestid.hint).textContent).toBe("Sentient Cat Ears: tap a lane to play it, or a Unit to Equip it to.");
      expect(at(bgTestid.card(own.uid)).dataset["legal"]).toBe("true");
      expect(at(bgTestid.card(asleep.uid)).dataset["legal"]).toBeUndefined();
      expect(at(bgTestid.zone("units", 3)).dataset["legal"]).toBe("true");
      tap(bgTestid.card(own.uid));
    } else drag(bgTestid.card(held.uid), "units-2");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 2 }]);
  });

  it.each(paths)("joins a Unit the card lists, in the lane it holds: %s", (path) => {
    const own = card(STEVEN);
    const held = card(TRAINER, { targets: [own.uid] });
    const store = show(shopView({ hand: [held], board: lanes(null, own) }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.card(own.uid));
    } else drag(bgTestid.card(held.uid), "units-2");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 2, target: own.uid }]);
  });

  it.each(paths)("moves a Unit, onto another's lane too: %s", (path) => {
    const [first, second] = [card(STEVEN), card(TRAINER)];
    const store = show(shopView({ board: lanes(first, second) }));
    if (path === "tap") {
      tap(bgTestid.card(first.uid));
      tap(bgTestid.zone("units", 4));
      tap(bgTestid.card(second.uid));
    } else {
      drag(bgTestid.card(first.uid), "units-4");
      drag(bgTestid.card(first.uid), "units-2");
    }
    expect(store.acted).toEqual([
      { type: "move", uid: first.uid, lane: 4 },
      { type: "move", uid: first.uid, lane: 2 },
    ]);
  });

  it.each(paths)("sells a Unit: %s", (path) => {
    const own = card(STEVEN, { sells: true });
    const store = show(shopView({ board: lanes(own) }));
    if (path === "tap") {
      tap(bgTestid.card(own.uid));
      tap(bgTestid.sell);
    } else drag(bgTestid.card(own.uid), "tavern");
    expect(store.acted).toEqual([{ type: "sell", uid: own.uid }]);
  });

  it("R9950001 offers a sale for what the rules say the tavern takes, whatever kind of card it is", () => {
    const [well, unit] = [card(WELL, { sells: true }), card(STEVEN)];
    const store = show(shopView({ hand: [unit], backrow: lanes(well), slots: 1 }));
    tap(bgTestid.card(unit.uid));
    expect(screen.queryByTestId(bgTestid.sell)).toBeNull();
    tap(bgTestid.card(unit.uid));
    tap(bgTestid.card(well.uid));
    tap(bgTestid.sell);
    drag(bgTestid.card(well.uid), "tavern");
    expect(store.acted).toEqual([
      { type: "sell", uid: well.uid },
      { type: "sell", uid: well.uid },
    ]);
  });

  it.each(paths)("sells a Field Spell: %s", (path) => {
    const own = card(WELL, { sells: true });
    const store = show(shopView({ backrow: lanes(own), slots: 1 }));
    if (path === "tap") {
      tap(bgTestid.card(own.uid));
      tap(bgTestid.sell);
    } else drag(bgTestid.card(own.uid), "tavern");
    expect(store.acted).toEqual([{ type: "sell", uid: own.uid }]);
  });

  it.each(paths)("plays a Cry and then chooses its Unit: %s", (path) => {
    const own = card(STEVEN);
    const held = card(TRAINER, { targets: [own.uid] });
    const store = show(shopView({ hand: [held], board: lanes(own) }));
    if (path === "tap") {
      tap(bgTestid.card(held.uid));
      tap(bgTestid.zone("units", 3));
    } else drag(bgTestid.card(held.uid), "units-3");
    expect(store.acted).toEqual([]);
    expect(at(bgTestid.hint).textContent).toBe("Choose a Unit.");
    expect(at(bgTestid.card(own.uid)).dataset["legal"]).toBe("true");
    tap(bgTestid.card(own.uid));
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 3, target: own.uid }]);
  });

  it("plays a Cry that has no Unit to choose at once, and an aim can be called off", () => {
    const own = card(STEVEN);
    const [none, some] = [card(TRAINER, { targets: [] }), card(TRAINER, { targets: [own.uid] })];
    const store = show(shopView({ hand: [none, some], board: lanes(own) }));
    tap(bgTestid.card(none.uid));
    tap(bgTestid.zone("units", 2));
    expect(store.acted).toEqual([{ type: "play", uid: none.uid, lane: 2 }]);
    tap(bgTestid.card(some.uid));
    tap(bgTestid.zone("units", 2));
    tap(bgTestid.cancel);
    expect(screen.queryByTestId(bgTestid.cancel)).toBeNull();
    expect(store.acted).toHaveLength(1);
  });

  it.each(paths)("casts a spell, aimed at a Unit or not: %s", (path) => {
    const own = card(STEVEN);
    const [coin, fortify] = [card(COIN), card(FORTIFY, { targets: [own.uid] })];
    const store = show(shopView({ hand: [coin, fortify], board: lanes(own) }));
    if (path === "tap") {
      tap(bgTestid.card(coin.uid));
      tap(bgTestid.cast);
      tap(bgTestid.card(fortify.uid));
      tap(bgTestid.cast);
      tap(bgTestid.card(own.uid));
    } else {
      drag(bgTestid.card(coin.uid), "side");
      drag(bgTestid.card(fortify.uid), "units-1");
    }
    expect(store.acted).toEqual([
      { type: "play", uid: coin.uid },
      { type: "play", uid: fortify.uid, target: own.uid },
    ]);
  });

  describe.each(["shop", "hand"] as const)("a target in the %s", (where) => {
    const target = card(STEVEN, { gold: 3 });
    const place = `${where === "shop" ? "tavern" : "hand"}-${String(target.uid)}`;
    const tableWith = (held: BgCardView[], changes: Partial<BgView["own"]> = {}): BgView =>
      shopView({
        hand: where === "hand" ? [...held, target] : held,
        shop: { ...shopView().own.shop, units: where === "shop" ? [target] : [] },
        ...changes,
      });

    it.each(["tap", "cast", "drag"] as const)("lights up and takes a spell: %s", (path) => {
      const fortify = card(FORTIFY, { targets: [target.uid] });
      const store = show(tableWith([fortify]));
      if (path === "drag") drag(bgTestid.card(fortify.uid), place);
      else {
        tap(bgTestid.card(fortify.uid));
        if (path === "cast") tap(bgTestid.cast);
        expect(at(bgTestid.card(target.uid)).dataset["legal"]).toBe("true");
        tap(bgTestid.card(target.uid));
      }
      expect(store.acted).toEqual([{ type: "play", uid: fortify.uid, target: target.uid }]);
    });

    it("lights up and takes a Cry, once its lane is chosen", () => {
      const held = card(TRAINER, { targets: [target.uid] });
      const store = show(tableWith([held], { board: lanes() }));
      tap(bgTestid.card(held.uid));
      tap(bgTestid.zone("units", 3));
      expect(at(bgTestid.card(target.uid)).dataset["legal"]).toBe("true");
      tap(bgTestid.card(target.uid));
      expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 3, target: target.uid }]);
    });

    it.each(paths)("lights up and takes the hero power: %s", (path) => {
      const base = tableWith([], { powerTargets: [target.uid], powerRefusal: undefined });
      const store = show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
      if (path === "tap") {
        tap(bgTestid.power);
        expect(at(bgTestid.card(target.uid)).dataset["legal"]).toBe("true");
        tap(bgTestid.card(target.uid));
      } else drag(bgTestid.power, place);
      expect(store.acted).toEqual([{ type: "heroPower", round: base.round, target: target.uid }]);
    });
  });

  it("R9254004 Rain Check asks for a Unit of the shop, and a kept one says so", () => {
    const [wanted, kept, own] = [card(STEVEN, { gold: 3 }), card(TRAINER, { gold: 3, kept: true }), card(STEVEN)];
    const check = card("bg-rain-check", { targets: [wanted.uid] });
    const store = show(shopView({ hand: [check], board: lanes(own), shop: { ...shopView().own.shop, units: [wanted, kept] } }));
    expect(within(at(bgTestid.card(kept.uid))).getByText("Kept")).toBeTruthy();
    expect(pressOf(kept.uid).getAttribute("aria-label")).toContain("In your next shop too");
    expect(within(at(bgTestid.card(wanted.uid))).queryByText("Kept")).toBeNull();
    tap(bgTestid.card(check.uid));
    tap(bgTestid.cast);
    expect(at(bgTestid.hint).textContent).toBe("Choose a Unit in the shop.");
    expect(at(bgTestid.card(own.uid)).dataset["legal"]).toBeUndefined();
    tap(bgTestid.card(wanted.uid));
    expect(store.acted).toEqual([{ type: "play", uid: check.uid, target: wanted.uid }]);
  });

  it("R9254000 says what the next combat starts with, until a card is chosen", () => {
    const own = card(STEVEN);
    show(shopView({ board: lanes(own), opening: ["bg-freeze-ray", "bg-hit-job"] }));
    expect(at(bgTestid.hint).textContent).toBe("Your next combat starts with Freeze Ray, Hit Job.");
    tap(bgTestid.card(own.uid));
    expect(at(bgTestid.hint).textContent).not.toContain("Freeze Ray");
  });

  it("R9945001 each Starship Piece on the board shows how many of a Starship's stand there", () => {
    const { starshipPieces } = bgConstants();
    const pieces = [card("bg-more-padding"), card("bg-salvage-tug"), card("bg-more-padding"), card("bg-salvage-tug")];
    const countOn = (uid: number): string | null | undefined => at(bgTestid.card(uid)).querySelector(".bg-pieces")?.textContent;
    const held = card("bg-more-padding");
    const plain = card(STEVEN);
    show(shopView({ hand: [held], board: lanes(plain, ...pieces.slice(0, 2)) }));
    for (const { uid } of pieces.slice(0, 2)) {
      expect(countOn(uid)).toBe(`2/${String(starshipPieces)}`);
      expect(pressOf(uid).getAttribute("aria-label")).toContain(`2 of ${String(starshipPieces)} Starship Pieces`);
    }
    expect([countOn(plain.uid), countOn(held.uid)]).toEqual([undefined, undefined]);
    expect(at(bgTestid.hint).textContent).not.toContain("Starship");
    cleanup();
    show(shopView({ board: lanes(plain, ...pieces) }));
    expect(countOn(pieces[0]?.uid ?? 0)).toBe(`${String(starshipPieces)}/${String(starshipPieces)}`);
  });

  it("R9965002 a Starship Piece says what the Starship has gained for good, once it has any", () => {
    const piece = card("bg-more-padding");
    const view = shopView({ board: lanes(piece) });
    show(view);
    expect(at(bgTestid.card(piece.uid)).querySelector(".bg-pieces__gained")).toBeNull();
    cleanup();
    show({ ...view, own: { ...view.own, starship: { attack: 4, health: 2 } } });
    expect(at(bgTestid.card(piece.uid)).querySelector(".bg-pieces__gained")?.textContent).toBe("+4/+2");
    expect(pressOf(piece.uid).getAttribute("aria-label")).toContain("Your Starship has +4/+2.");
  });

  it("R9945001 no count where the hero brings a Starship of its own", () => {
    const hero = Object.values(bgContent().heroes).find(({ power }) => power.passives?.some(({ type }) => type === "starship"));
    if (hero === undefined) throw new Error("no such hero");
    const piece = card("bg-more-padding");
    const view = shopView({ board: lanes(piece) });
    show({ ...view, seats: view.seats.map((seat) => (seat.seat === view.seat ? { ...seat, hero: hero.id } : seat)) });
    expect(at(bgTestid.card(piece.uid)).querySelector(".bg-pieces")).toBeNull();
  });

  it("a Unit let go on a card for sale is sold, and a card for sale let go on the hand is bought", () => {
    const [own, wanted, held] = [card(STEVEN), card(TRAINER, { gold: 3 }), card(COIN)];
    const store = show(shopView({ hand: [held], board: lanes(own), shop: { ...shopView().own.shop, units: [wanted] } }));
    drag(bgTestid.card(own.uid), `tavern-${String(wanted.uid)}`);
    drag(bgTestid.card(wanted.uid), `hand-${String(held.uid)}`);
    drag(bgTestid.card(wanted.uid), "hand");
    expect(store.acted).toEqual([
      { type: "sell", uid: own.uid },
      { type: "buy", uid: wanted.uid },
      { type: "buy", uid: wanted.uid },
    ]);
  });

  it.each(["mouse", "touch"] as const)("a card put back in the hand asks for nothing, a spell too: %s", (kind) => {
    const own = card(STEVEN);
    const [coin, fortify, unit] = [card(COIN), card(FORTIFY, { targets: [own.uid] }), card(TRAINER)];
    const store = show(shopView({ hand: [coin, fortify, unit], board: lanes(own) }));
    for (const held of [coin, fortify, unit]) {
      for (const where of [`hand-${String(held.uid)}`, `hand-${String(unit.uid)}`, "hand"]) drag(bgTestid.card(held.uid), where, kind);
    }
    expect(store.acted).toEqual([]);
    expect(screen.queryByTestId(bgTestid.cancel)).toBeNull();
    drag(bgTestid.card(coin.uid), "side", kind);
    expect(store.acted).toEqual([{ type: "play", uid: coin.uid }]);
  });

  it.each(paths)("aims the hero power: %s", (path) => {
    const own = card(STEVEN);
    const base = shopView({ board: lanes(own), powerTargets: [own.uid], powerRefusal: undefined });
    const store = show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    if (path === "tap") {
      tap(bgTestid.power);
      expect(store.acted).toEqual([]);
      tap(bgTestid.card(own.uid));
    } else drag(bgTestid.power, "units-1");
    expect(store.acted).toEqual([{ type: "heroPower", round: base.round, target: own.uid }]);
  });

  it("asks for a power that cannot be used, so the answer says why", () => {
    const own = card(STEVEN);
    const base = shopView({ board: lanes(own), powerTargets: [own.uid], powerRefusal: "Copy Cats is spent for this game." });
    const store = show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-the-felinors" } : seat)) });
    tap(bgTestid.power);
    expect(store.acted).toEqual([{ type: "heroPower", round: base.round }]);
  });

  it("a finger scrolls the hand across, and lifts a card up out of it", () => {
    const held = card(STEVEN);
    const store = show(shopView({ hand: [held] }));
    const source = at(bgTestid.card(held.uid));
    const touch = { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0 };
    fireEvent.pointerDown(source, { ...touch, clientX: 45, clientY: 10 });
    fireEvent.pointerMove(source, { ...touch, clientX: 45 + DRAG_THRESHOLD_PX * 2, clientY: 12 });
    expect(screen.queryByTestId(bgTestid.ghost)).toBeNull();
    fireEvent.pointerUp(source, { ...touch, clientX: 45 + DRAG_THRESHOLD_PX * 2, clientY: 12 });
    drag(bgTestid.card(held.uid), "units-1", "touch");
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 1 }]);
  });

  it("a keyboard selects and places a card", () => {
    const held = card(STEVEN);
    const store = show(shopView({ hand: [held] }));
    fireEvent.keyDown(pressOf(held.uid), { key: "Enter" });
    fireEvent.keyDown(at(bgTestid.zone("units", 1)), { key: " " });
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 1 }]);
  });

  it("refreshes, freezes, raises the tier and says it is ready", () => {
    const view = shopView();
    const store = show(view);
    tap(bgTestid.refresh);
    tap(bgTestid.freeze);
    tap(bgTestid.tierUp);
    tap(bgTestid.ready);
    expect(store.acted).toEqual([
      { type: "refresh", round: view.round },
      { type: "freeze", on: true },
      { type: "tierUp", tier: 2 },
      { type: "ready", round: view.round, phase: "shop" },
    ]);
    act(() => {
      store.set({ view: shopView({ shop: { ...view.own.shop, frozen: true } }) });
    });
    expect(at(bgTestid.shop).dataset["frozen"]).toBe("true");
    expect(at(bgTestid.freeze).getAttribute("aria-pressed")).toBe("true");
    tap(bgTestid.freeze);
    expect(store.acted.at(-1)).toEqual({ type: "freeze", on: false });
  });
});

/**
 * The field as a screen lays it: five lanes in a row over the backrow, 10px apart inside `.bg-lanes`, and every other
 * drop below it. A point over none of them is outside.
 */
const LANE_LEFT = (lane: number): number => 50 + (lane - 1) * 100;
const ROW_TOP = { units: 120, backrow: 260 } as const;
const OUTSIDE = { clientX: 700, clientY: 20 };

function layField(): void {
  const box = (element: HTMLElement, left: number, top: number, width: number, height: number): void => {
    element.getBoundingClientRect = () => ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) });
  };
  let below = 500;
  for (const drop of document.querySelectorAll<HTMLElement>("[data-bg-drop]")) {
    const [on, number] = (drop.dataset["bgDrop"] ?? "").split("-");
    if (on === "side") box(drop, 0, 100, 600, 300);
    else if (on === "units" || on === "backrow") box(drop, LANE_LEFT(Number(number)), ROW_TOP[on], 90, 90);
    else box(drop, 0, (below += 100), 90, 90);
  }
}

/** A point on the field right of `lane`, between it and the next: nearer the next one. */
const gapAfter = (lane: number): { clientX: number; clientY: number } => ({ clientX: LANE_LEFT(lane) + 96, clientY: ROW_TOP.units + 45 });
const middleOf = (row: "units" | "backrow", lane: number): { clientX: number; clientY: number } => ({ clientX: LANE_LEFT(lane) + 45, clientY: ROW_TOP[row] + 45 });

/** Lifts `from` and holds it over `end`; what it returns lets it go. */
function carry(from: string, end: { clientX: number; clientY: number }, kind: "mouse" | "touch" = "mouse"): () => void {
  layField();
  const shared = { pointerType: kind, pointerId: 1, isPrimary: true, button: 0 };
  const source = at(from);
  fireEvent.pointerDown(source, { ...shared, clientX: 45, clientY: 800 });
  fireEvent.pointerMove(source, { ...shared, clientX: 45, clientY: 800 - DRAG_THRESHOLD_PX - 1 });
  layField();
  fireEvent.pointerMove(source, { ...shared, ...end });
  return () => {
    fireEvent.pointerUp(source, { ...shared, ...end });
  };
}

const overNow = (): (string | undefined)[] => [...document.querySelectorAll<HTMLElement>('[data-drop="over"]')].map((drop) => drop.dataset["bgDrop"]);
const zoneLit = (row: "units" | "backrow", lane: number): string | undefined => at(bgTestid.zone(row, lane)).dataset["legal"];
const fieldLit = (): string | undefined => document.querySelector<HTMLElement>(".bg-lanes")?.dataset["lit"];

describe("a card dragged onto the field", () => {
  it.each(["mouse", "touch"] as const)("R10225000 a Unit let go between two lanes is played to the nearest empty one: %s", (kind) => {
    const [held, own] = [card(STEVEN), card(TRAINER)];
    const store = show(shopView({ hand: [held], board: lanes(null, null, own) }));
    // Right of lane 2 the nearest lane is 3, which is held: the nearest empty one is 2.
    const release = carry(bgTestid.card(held.uid), gapAfter(2), kind);
    expect(overNow()).toEqual(["units-2"]);
    release();
    // Left of every lane, the field's own band.
    carry(bgTestid.card(held.uid), { clientX: 5, clientY: ROW_TOP.units }, kind)();
    // Right of lane 3 the nearest is 4, not the first free one.
    carry(bgTestid.card(held.uid), gapAfter(3), kind)();
    expect(store.acted).toEqual([2, 1, 4].map((lane) => ({ type: "play", uid: held.uid, lane })));
    expect(overNow()).toEqual([]);
  });

  it("R10225000 a backrow card let go between places goes to the nearest empty slot", () => {
    const [held, set] = [card(WELL), card(WELL)];
    const store = show(shopView({ hand: [held], backrow: lanes(set), slots: 2 }));
    carry(bgTestid.card(held.uid), { clientX: 5, clientY: ROW_TOP.backrow })();
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 2 }]);
  });

  it("R10225000 a card let go between places never replaces or Equips", () => {
    const board = [card(STEVEN), card(STEVEN), card(STEVEN), card(STEVEN), card(STEVEN)];
    const ears = card("bg-sentient-cat-ears", { hosts: board.map((unit) => unit.uid) });
    const [well, set] = [card(WELL), card(WELL)];
    const store = show(shopView({ hand: [ears, well], board, backrow: lanes(set), slots: 1 }));
    for (const held of [ears, well]) {
      carry(bgTestid.card(held.uid), gapAfter(1))();
      carry(bgTestid.card(held.uid), { clientX: 5, clientY: ROW_TOP.backrow })();
    }
    expect(store.acted).toEqual([]);
    expect(screen.queryByTestId(bgTestid.cancel)).toBeNull();
  });

  it("R10225000 a dragged card lights the places it can go", () => {
    const [host, asleep, set] = [card(STEVEN), card(STEVEN), card(WELL)];
    const [unit, well] = [card(TRAINER), card(WELL)];
    const ears = card("bg-sentient-cat-ears", { hosts: [host.uid] });
    const fortify = card(FORTIFY, { targets: [host.uid] });
    show(shopView({ hand: [unit, well, ears, fortify], board: lanes(host, asleep), backrow: lanes(set), slots: 2 }));
    const cardLit = (uid: number): string | undefined => at(bgTestid.card(uid)).dataset["legal"];
    const state = (): unknown => ({
      units: [1, 3].map((lane) => zoneLit("units", lane)),
      backrow: [1, 2, 3].map((lane) => zoneLit("backrow", lane)),
      cards: [host, asleep, set].map((own) => cardLit(own.uid)),
      field: fieldLit(),
    });
    const nothing = { units: ["false", "false"], backrow: ["false", "false", "false"], cards: [undefined, undefined, undefined], field: undefined };
    const cases: [number, object][] = [
      [unit.uid, { units: ["false", "true"] }],
      [well.uid, { backrow: ["true", "true", "false"], cards: [undefined, undefined, "true"] }],
      [ears.uid, { units: ["false", "true"], cards: ["true", undefined, undefined] }],
      [fortify.uid, { cards: ["true", undefined, undefined], field: "true" }],
    ];
    for (const [uid, changes] of cases) {
      const release = carry(bgTestid.card(uid), OUTSIDE);
      expect(state()).toEqual({ ...nothing, ...changes });
      release();
      expect(state()).toEqual(nothing);
    }
    carry(bgTestid.card(fortify.uid), OUTSIDE);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(state()).toEqual(nothing);
  });

  /** Between two places of a row, nearer the one right of `lane`. */
  const gapIn = (row: "units" | "backrow", lane: number): { clientX: number; clientY: number } => ({ clientX: LANE_LEFT(lane) + 96, clientY: ROW_TOP[row] + 45 });
  const flexible = (): BgCardView => card(WHELP, { flexible: true });

  it.each(["mouse", "touch"] as const)("R9948003 a Flexible Unit is dropped on a slot, or beside one, or beside a lane: %s", (kind) => {
    const [held, own] = [flexible(), card(STEVEN)];
    const store = show(shopView({ hand: [held], board: lanes(own), backrow: lanes(null, null, card(WELL)), slots: 4 }));
    carry(bgTestid.card(held.uid), middleOf("backrow", 2), kind)();
    // Slot 3 is nearest across and holds a card, which a near miss never replaces: 2 and 4 are left, and 2 is nearer.
    const release = carry(bgTestid.card(held.uid), gapIn("backrow", 2), kind);
    expect(overNow()).toEqual(["backrow-2"]);
    release();
    carry(bgTestid.card(held.uid), gapIn("units", 2), kind)();
    carry(bgTestid.card(held.uid), middleOf("backrow", 3), kind)();
    expect(store.acted).toEqual([7, 7, 3, 8].map((lane) => ({ type: "play", uid: held.uid, lane })));
  });

  it("R9948003 a row with nothing empty leaves a near miss to the other", () => {
    const held = flexible();
    const store = show(shopView({ hand: [held], board: lanes(), backrow: lanes(card(WELL)), slots: 1 }));
    carry(bgTestid.card(held.uid), gapIn("backrow", 1))();
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 2 }]);
  });

  it.each(["mouse", "touch"] as const)("R9948003 a third Unit goes to the lanes, and on a slot asks for what a tap does: %s", (kind) => {
    const held = flexible();
    const store = show(shopView({ hand: [held], board: lanes(), backrow: lanes(flexible(), flexible()), slots: 5 }));
    carry(bgTestid.card(held.uid), gapIn("backrow", 3), kind)();
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 4 }]);
    const lift = carry(bgTestid.card(held.uid), middleOf("backrow", 3), kind);
    expect([zoneLit("units", 1), zoneLit("backrow", 3)]).toEqual(["true", "false"]);
    lift();
    tap(bgTestid.card(held.uid));
    tap(bgTestid.zone("backrow", 3));
    const [, dragged, tapped] = store.acted;
    expect(dragged).toEqual({ type: "play", uid: held.uid, lane: 8 });
    expect(tapped).toEqual(dragged);
  });

  it.each(["mouse", "touch"] as const)("R9948000 a Unit is dragged between the rows, and onto a Unit there: %s", (kind) => {
    const [front, rear, plain] = [flexible(), flexible(), card(STEVEN)];
    const store = show(shopView({ board: lanes(front, plain), backrow: lanes(null, rear), slots: 3 }));
    const carried: [number, { clientX: number; clientY: number }][] = [
      [front.uid, middleOf("backrow", 3)],
      [front.uid, middleOf("backrow", 2)],
      [rear.uid, middleOf("units", 4)],
      [plain.uid, middleOf("backrow", 1)],
    ];
    for (const [uid, end] of carried) carry(bgTestid.card(uid), end, kind)();
    // The last is refused, and the refusal says why.
    expect(store.acted).toEqual([
      { type: "move", uid: front.uid, lane: 8 },
      { type: "move", uid: front.uid, lane: 7 },
      { type: "move", uid: rear.uid, lane: 4 },
      { type: "move", uid: plain.uid, lane: 6 },
    ]);
  });

  it.each(["mouse", "touch"] as const)("R10225000 a backrow card drops where it did beside a Unit there: %s", (kind) => {
    const [held, set, rear] = [card(WELL), card(WELL), flexible()];
    const store = show(shopView({ hand: [held], board: lanes(), backrow: lanes(rear, set), slots: 3 }));
    const release = carry(bgTestid.card(held.uid), middleOf("backrow", 3), kind);
    expect([1, 2, 3].map((lane) => zoneLit("backrow", lane))).toEqual(["false", "true", "true"]);
    expect(zoneLit("units", 1)).toBe("false");
    release();
    carry(bgTestid.card(held.uid), middleOf("backrow", 2), kind)();
    carry(bgTestid.card(held.uid), { clientX: 5, clientY: ROW_TOP.backrow }, kind)();
    expect(store.acted).toEqual([3, 2, 3].map((lane) => ({ type: "play", uid: held.uid, lane })));
  });

  it("R9948003 a dragged Flexible Unit lights both rows, and the set card it would replace", () => {
    const [held, own, set, rear] = [flexible(), card(STEVEN), card(WELL), flexible()];
    show(shopView({ hand: [held], board: lanes(own), backrow: lanes(set, rear), slots: 3 }));
    carry(bgTestid.card(held.uid), OUTSIDE);
    expect([1, 2].map((lane) => zoneLit("units", lane))).toEqual(["false", "true"]);
    expect([1, 2, 3, 4].map((lane) => zoneLit("backrow", lane))).toEqual(["true", "false", "true", "false"]);
  });

  it("a card let go outside the field, or on a row that takes no such card, stays in the hand", () => {
    const [unit, well] = [card(TRAINER, { targets: [] }), card(WELL)];
    const store = show(shopView({ hand: [unit, well], board: lanes(), slots: 1 }));
    carry(bgTestid.card(unit.uid), OUTSIDE)();
    carry(bgTestid.card(well.uid), OUTSIDE)();
    carry(bgTestid.card(unit.uid), middleOf("backrow", 1))();
    carry(bgTestid.card(well.uid), middleOf("units", 1))();
    expect(store.acted).toEqual([]);
    expect(screen.queryByTestId(bgTestid.cancel)).toBeNull();
    expect(within(at(bgTestid.hand)).getByTestId(bgTestid.card(unit.uid))).toBeTruthy();
  });

  it("a Cry let go between lanes asks for its Unit, then plays to that lane", () => {
    const own = card(STEVEN);
    const held = card(TRAINER, { targets: [own.uid] });
    const store = show(shopView({ hand: [held], board: lanes(own) }));
    carry(bgTestid.card(held.uid), gapAfter(2))();
    expect(store.acted).toEqual([]);
    expect(at(bgTestid.hint).textContent).toBe("Choose a Unit.");
    tap(bgTestid.card(own.uid));
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 3, target: own.uid }]);
  });

  it("the card follows the pointer, and fades where it was", () => {
    const held = card(STEVEN);
    const store = show(shopView({ hand: [held] }));
    const source = at(bgTestid.card(held.uid));
    carry(bgTestid.card(held.uid), OUTSIDE, "touch");
    const ghost = at(bgTestid.ghost);
    expect(ghost.textContent).toContain(bgContent().units[STEVEN]?.name ?? "?");
    expect(ghost.querySelector(".cf")).not.toBeNull();
    expect(ghost.dataset["finger"]).toBe("true");
    expect(ghost.style.translate).toBe(`${String(OUTSIDE.clientX)}px ${String(OUTSIDE.clientY)}px`);
    // Nothing in it is found as a card.
    expect(ghost.querySelector("[data-testid], [data-uid], [data-bg-drag]")).toBeNull();
    expect(source.hasAttribute("data-bg-lifted")).toBe(true);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(bgTestid.ghost)).toBeNull();
    expect(source.hasAttribute("data-bg-lifted")).toBe(false);
    expect(store.acted).toEqual([]);
  });
});

describe("what the shop says", () => {
  it("#10908 a card for sale shows the same price in the played shop and in a watched one", () => {
    const wanted = card(STEVEN, { gold: 7 });
    const held = card(STEVEN);
    const view = shopView({ shop: { ...shopView().own.shop, units: [wanted] }, hand: [held] });
    const drawn = [BattlegroundsScreen, WatchedShop].map((Screen) => {
      render(
        <BattlegroundsContext.Provider value={testStore(view)}>
          <Screen />
        </BattlegroundsContext.Provider>,
      );
      const sold = at(bgTestid.card(wanted.uid));
      const price = sold.querySelector(".bg-price");
      expect(price?.textContent).toBe("7");
      expect(price?.parentElement).toBe(sold);
      expect(at(bgTestid.card(held.uid)).querySelector(".bg-price")).toBeNull();
      cleanup();
      return price?.outerHTML;
    });
    expect(drawn[0]).toBe(drawn[1]);
  });

  it("a refusal is read out, and again when it comes twice", () => {
    const wanted = card(STEVEN, { gold: 3 });
    const store = show(shopView({ shop: { ...shopView().own.shop, units: [wanted] } }));
    tap(bgTestid.card(wanted.uid));
    act(() => {
      store.set({ refusal: { text: "Your hand is full.", count: 1 } });
    });
    const line = at(bgTestid.refusal);
    expect(line.getAttribute("role")).toBe("status");
    expect(line.textContent).toBe("Your hand is full.");
    const words = line.firstChild;
    act(() => {
      store.set({ refusal: { text: "Your hand is full.", count: 2 } });
    });
    expect(line.firstChild).not.toBe(words);
    // The card is still chosen, and choosing another puts the refusal away.
    expect(pressOf(wanted.uid).getAttribute("aria-pressed")).toBe("true");
    tap(bgTestid.card(wanted.uid));
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
  });

  it("a locked backrow slot is drawn locked with the tier that opens it, and still answers a press", () => {
    const held = card(WELL);
    const store = show(shopView({ hand: [held], slots: 1 }));
    const locked = at(bgTestid.zone("backrow", 4));
    expect(locked.dataset["locked"]).toBe("true");
    expect(locked.getAttribute("aria-label")).toBe("Your backrow, lane 4, opens at Tier 5");
    tap(bgTestid.card(held.uid));
    expect(locked.dataset["legal"]).toBe("false");
    tap(bgTestid.zone("backrow", 4));
    expect(store.acted).toEqual([{ type: "play", uid: held.uid, lane: 4 }]);
  });

  it("a Trap hidden from its own player is a card back", () => {
    const { id: _id, ...hidden } = card("bg-pocket-peptides");
    show(shopView({ backrow: lanes(hidden), slots: 1 }));
    expect(pressOf(hidden.uid).getAttribute("aria-label")).toBe("A Trap hidden from you");
  });

  it("the selected card can be read whole", () => {
    const wanted = card(TRAINER, { gold: 3 });
    show(shopView({ shop: { ...shopView().own.shop, units: [wanted] } }));
    tap(bgTestid.card(wanted.uid));
    tap(bgTestid.inspect);
    const sheet = screen.getByRole("dialog");
    expect(sheet.textContent).toContain("another of your Humans");
    expect(sheet.querySelector(".cost-gem")?.getAttribute("data-tier")).toBe("1");
  });

  it("R9260000 the copy that would make a Radiant one glows", () => {
    const [third, other] = [card(STEVEN, { completes: true }), card(TRAINER, { completes: false })];
    show(shopView({ shop: { ...shopView().own.shop, units: [third, other] } }));
    expect(at(bgTestid.card(third.uid)).dataset["completes"]).toBe("true");
    expect(pressOf(third.uid).getAttribute("aria-label")).toContain("Makes a Radiant copy");
    expect(at(bgTestid.card(other.uid)).dataset["completes"]).toBeUndefined();
  });

  it("copies becoming a Radiant one is shown, and a Radiant card from elsewhere is not", () => {
    vi.useFakeTimers();
    const copies = [card(STEVEN), card(STEVEN)];
    const store = show(shopView({ hand: copies }));
    const [made, given] = [card(STEVEN, { radiant: true }), card(TRAINER, { radiant: true })];
    act(() => {
      store.set({ view: shopView({ hand: [made, given] }) });
    });
    expect(at(bgTestid.card(made.uid)).dataset["fused"]).toBe("true");
    expect(at(bgTestid.card(given.uid)).dataset["fused"]).toBeUndefined();
    expect(at(bgTestid.hint).textContent).toBe("Your copies became a Radiant Spikey Steven.");
    act(() => {
      vi.advanceTimersByTime(FUSED_SHOWN_MS);
    });
    expect(at(bgTestid.card(made.uid)).dataset["fused"]).toBeUndefined();
  });

  it("the standings say each hero, Health, Armor, tier and streak, and who is next", () => {
    const base = shopView();
    show({
      ...base,
      next: { seat: 2, ghost: false },
      seats: base.seats.map((seat) => (seat.seat === 2 ? { ...seat, hero: "bg-hero-gary", health: 21, armor: 4, tier: 3, streak: -2 } : seat)),
    });
    const foe = at(bgTestid.standing(2));
    expect(foe.dataset["next"]).toBe("true");
    expect(foe.querySelector(".bg-heard")?.textContent).toBe(
      "Player 3. Gary the Gambler. 21 Health, 4 Armor. Tier 3. Losses in a row: 2. You fight them next",
    );
  });

  it("R10354005 your hero's seat says its Health and Armor, Health below 0 read as 0", () => {
    const base = shopView();
    const seated = (health: number): BgView => ({
      ...base,
      seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary", health, armor: 4 } : seat)),
    });
    const heard = (): string | null | undefined => at(bgTestid.heroInfo).querySelector(".bg-heard")?.textContent;
    const store = show(seated(21));
    expect(heard()).toBe("Your hero. Gary the Gambler. 21 Health, 4 Armor");
    act(() => {
      store.set({ view: seated(-14) });
    });
    expect(heard()).toBe("Your hero. Gary the Gambler. 0 Health, 4 Armor");
  });

  it("R9950000 a standing hint is drawn in the first shop alone, and read out in each", () => {
    const words = "Drag a card, or tap it to see what you can do.";
    show(shopView());
    expect(at(bgTestid.hint).textContent).toBe(words);
    expect(at(bgTestid.hint).className).toBe("bg-hint");
    cleanup();
    const wanted = card(STEVEN, { gold: 3 });
    const later = { ...shopView({ shop: { ...shopView().own.shop, units: [wanted] } }), round: 2 };
    show(later);
    expect(at(bgTestid.hint).textContent).toBe(words);
    expect(at(bgTestid.hint).className).toBe("bg-heard");
  });

  it("R9950000 an icon that stands without words says them to a reader, and its price", () => {
    show(shopView());
    for (const [id, name] of [
      [bgTestid.tierUp, /^To tier 2, \d+ gold$/],
      [bgTestid.refresh, /^Refresh, 1 gold$/],
      [bgTestid.freeze, /^Freeze$/],
    ] as const) {
      expect(at(id).getAttribute("aria-label")).toMatch(name);
      expect(at(id).title).toBe("");
    }
    expect(at(bgTestid.gold).textContent).toContain("gold");
  });

  it("the buy button names its gold", () => {
    const wanted = card(STEVEN, { gold: 3 });
    show(shopView({ shop: { ...shopView().own.shop, units: [wanted] } }));
    tap(bgTestid.card(wanted.uid));
    expect(at(bgTestid.buy).textContent).toBe("Buy (3 gold)");
  });

  it("the sell button names its gold", () => {
    const own = card(STEVEN, { sells: true, gold: 2 });
    show(shopView({ board: lanes(own) }));
    tap(bgTestid.card(own.uid));
    expect(at(bgTestid.sell).textContent).toBe("Sell (2 gold)");
  });

  it("the clock shows what is left, urgent at the end", () => {
    vi.useFakeTimers();
    const store = show(shopView());
    act(() => {
      store.set({ deadline: performance.now() + 5000 });
    });
    expect(at(bgTestid.clock).dataset["urgent"]).toBe("true");
  });

  it("your hero's window holds its power and the augments picked", () => {
    const base = shopView({ augments: ["bg-aug-midlane-menace", "bg-aug-extra-shelf"], augmentNumbers: { "bg-aug-midlane-menace": 4 } });
    show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    tap(bgTestid.heroInfo);
    expect(at(bgTestid.heroDialog).textContent).toContain("Flip 4 coins for one of your Units");
    expect(at(bgTestid.heroDialog).textContent).toContain("has Cleave and +4/+4.");
    expect(at(bgTestid.heroDialog).textContent).toContain("Your shops show 1 more Unit.");
  });

  it("R2108000 your hero's window with no augments draws the shared empty state", () => {
    const seated = (view: BgView): BgView => ({ ...view, seats: view.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    const store = show(seated(shopView()));
    tap(bgTestid.heroInfo);
    const words = at(bgTestid.heroNoAugments);
    expect(words.textContent).toBe("You have no augments yet.");
    expect(expectEmptyState(words).querySelector("a, button")).toBeNull();
    act(() => {
      store.set({ view: seated(shopView({ augments: ["bg-aug-extra-shelf"] })) });
    });
    expect(at(bgTestid.heroDialog).textContent).toContain("Your shops show 1 more Unit.");
    expect(screen.queryByTestId(bgTestid.heroNoAugments)).toBeNull();
  });
});

describe("the picks over the shop", () => {
  const options = (): string[] => Object.keys(bgContent().augments).slice(0, 3);
  let names: string[] = [];

  beforeEach(() => {
    names = options();
  });

  it("R9260001 an augment is picked or swapped before a find", () => {
    const found = card(STEVEN);
    const augmentNumbers = Object.fromEntries(names.map((id) => [id, 5]));
    const store = show(shopView({ offer: { options: names, swapped: [false, true, false], swappable: [true, false, true] }, augmentNumbers, finds: [{ options: [found] }] }));
    const pick = at(bgTestid.augments);
    expect(screen.queryByTestId(bgTestid.find)).toBeNull();
    for (const id of names) {
      const augment = bgContent().augments[id];
      expect(pick.textContent).toContain(augment?.text.replaceAll("{n}", "5"));
      expect(pick.textContent).toContain(augment?.name);
    }
    expect((at(bgTestid.swap(names[1] ?? "")) as HTMLButtonElement).disabled).toBe(true);
    tap(bgTestid.swap(names[0] ?? ""));
    tap(bgTestid.augment(names[2] ?? ""));
    expect(store.acted).toEqual([
      { type: "swapAugment", id: names[0] },
      { type: "pickAugment", id: names[2] },
    ]);
  });

  it("R9260001 the augment pick can be put aside to see the board, and its button and Ready bring it back", () => {
    const offer = { options: names, swapped: [false, false, false], swappable: [true, true, true] };
    const view = shopView({ offer, finds: [{ options: [card(STEVEN)] }] });
    const store = show(view);
    act(() => {
      store.set({ refusal: { text: "Not enough gold: this costs 1.", count: 1 } });
    });
    for (const [leave, back] of [
      [() => tap(bgTestid.augmentsClose), bgTestid.augmentsOpen],
      [() => fireEvent.keyDown(document, { key: "Escape" }), bgTestid.ready],
    ] as const) {
      leave();
      expect(screen.queryByTestId(bgTestid.augments)).toBeNull();
      // The find still waits for the augment.
      expect(screen.queryByTestId(bgTestid.find)).toBeNull();
      expect(screen.queryByTestId(bgTestid.findOpen)).toBeNull();
      tap(back);
      expect(at(bgTestid.augments).textContent).not.toContain("Not enough gold");
      expect(screen.queryByTestId(bgTestid.augmentsOpen)).toBeNull();
    }
    expect(store.acted).toEqual([]);

    tap(bgTestid.augmentsClose);
    act(() => {
      store.set({ view: { ...view, round: view.round + 3 } });
    });
    expect(screen.queryByTestId(bgTestid.augments), "another round's offer opens by itself").not.toBeNull();
    act(() => {
      store.set({ view: { ...view, own: { ...view.own, offer: null, finds: [] } } });
    });
    tap(bgTestid.ready);
    expect(store.acted).toEqual([{ type: "ready", round: view.round, phase: view.phase }]);
  });

  it("R10318001 each option of a find has its tribes and its words beside it, for a card too small to print them", () => {
    const potions = ["bg-volcanic-potion", "bg-greater-healing-potion", "bg-blastcrystal-potion"].map((id) => card(id));
    show(shopView({ finds: [{ options: potions, to: "cast" }] }));
    const words = (): (string | null)[] => [...at(bgTestid.find).querySelectorAll(".bg-find__words")].map((element) => element.textContent);
    expect(words()).toEqual(["Next combat: Your Units have +2 Attack.", "Next combat: Your Units have +3 Health.", "Next combat: Your leftmost Unit has Cleave."]);
    cleanup();
    show(shopView({ finds: [{ options: [card(TRAINER)] }] }));
    expect(words()).toEqual([expect.stringMatching(/^Human.*Cry: /su)]);
  });

  it("R9249008 an option with no augment left to swap to cannot be swapped, and can still be picked", () => {
    const store = show(shopView({ offer: { options: names, swapped: [false, false, false], swappable: [true, false, true] } }));
    const spent = at(bgTestid.swap(names[1] ?? "")) as HTMLButtonElement;
    expect(spent.disabled).toBe(true);
    expect(spent.textContent).toBe("Swap");
    tap(bgTestid.swap(names[1] ?? ""));
    expect(store.acted).toEqual([]);
    expect((at(bgTestid.swap(names[0] ?? "")) as HTMLButtonElement).disabled).toBe(false);
    expect(at(bgTestid.augments).textContent).toContain("There is no other augment left to swap to.");
    expect(at(bgTestid.augments).textContent).not.toContain("You can swap each option once.");
    tap(bgTestid.swap(names[0] ?? ""));
    tap(bgTestid.augment(names[1] ?? ""));
    expect(store.acted).toEqual([
      { type: "swapAugment", id: names[0] },
      { type: "pickAugment", id: names[1] },
    ]);
  });

  it("R9249008 the pick promises a swap on each option while there is one, a swapped option included", () => {
    show(shopView({ offer: { options: names, swapped: [false, false, false], swappable: [true, true, true] } }));
    expect(at(bgTestid.augments).textContent).toContain("You can swap each option once.");
    cleanup();
    show(shopView({ offer: { options: names, swapped: [false, true, false], swappable: [true, false, true] } }));
    expect(at(bgTestid.augments).textContent).toContain("You can swap each option once.");
    expect(at(bgTestid.swap(names[1] ?? "")).textContent).toBe("Swapped");
  });

  it("R9255004 a find says when its pick is cast, and when the others go back to the shop", () => {
    const options = [card(STEVEN)];
    show(shopView({ finds: [{ options, to: "cast" }] }));
    expect(at(bgTestid.find).textContent).toContain("Pick a card to cast now");
    cleanup();
    show(shopView({ finds: [{ options, to: "shop" }] }));
    expect(at(bgTestid.find).textContent).toContain("Pick a card for your hand");
    expect(at(bgTestid.find).textContent).toContain("The others go back to your shop.");
  });

  it("#9608 a find's two sentences join with no space in Traditional Chinese", () => {
    const [others, after] = ["其餘的牌回到你的商店。", "之後還可選擇：{left}"];
    setLocaleForTests("zh-TW", { "The others go back to your shop.": others, "Picks after this one: {left}": after });
    const options = [card(STEVEN)];
    show(shopView({ finds: [{ options, to: "shop" }, { options }] }));
    expect(at(bgTestid.find).textContent).toContain("其餘的牌回到你的商店。之後還可選擇：1");
  });

  it("R9260001 a find can wait while a card is played or sold, and comes back", () => {
    const found = [card(STEVEN), card(TRAINER), card("bg-tubbs")];
    const store = show(shopView({ finds: [{ options: found }, { options: [card(STEVEN)] }] }));
    expect(at(bgTestid.find).textContent).toContain("Picks after this one: 1");
    act(() => {
      store.set({ refusal: { text: "Your hand is full: play or sell a card first.", count: 1 } });
    });
    expect(at(bgTestid.find).textContent).toContain("Your hand is full: play or sell a card first.");
    tap(bgTestid.findClose);
    expect(screen.queryByTestId(bgTestid.find)).toBeNull();
    tap(bgTestid.findOpen);
    tap(bgTestid.findCard(found[1]?.uid ?? 0));
    expect(store.acted).toEqual([{ type: "pickFind", uid: found[1]?.uid }]);
  });

  it("#10740 both picks share one shell, and the hero sheet keeps its own", () => {
    const offer = { options: names, swapped: [false, false, false], swappable: [true, true, true] };
    for (const [view, dialog, close, list] of [
      [shopView({ offer }), bgTestid.augments, bgTestid.augmentsClose, "bg-augments"],
      [shopView({ finds: [{ options: [card(STEVEN)] }] }), bgTestid.find, bgTestid.findClose, "bg-finds"],
    ] as const) {
      const store = show(view);
      const panel = at(dialog);
      expect(panel.classList.contains("bg-dialog")).toBe(true);
      expect(within(panel).getByTestId(close).getAttribute("aria-label")).toBe("View the board");
      // A live region: there and empty before it has anything to say, just ahead of the options.
      const line = within(panel).getByRole("status");
      expect(line.textContent).toBe("");
      expect(line.nextElementSibling?.className).toBe(list);
      act(() => {
        store.set({ refusal: { text: "Your hand is full.", count: 1 } });
      });
      expect(line.textContent).toBe("Your hand is full.");
      expect(panel.querySelector(".dialog__actions")).toBeNull();
      cleanup();
    }
    show(shopView({ finds: [{ options: [card(STEVEN)] }] }));
    expect(at(bgTestid.find).hasAttribute("aria-describedby")).toBe(false);
    cleanup();
    const base = shopView();
    show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    tap(bgTestid.heroInfo);
    const sheet = within(at(bgTestid.heroDialog));
    expect(sheet.queryByRole("status")).toBeNull();
    expect(sheet.getByRole("button", { name: "Close" })).toBeTruthy();
  });
});

describe("the shop's covering dialogs carry the phase clock", () => {
  const offerOf = (): { options: string[]; swapped: boolean[]; swappable: boolean[] } => {
    const options = Object.keys(bgContent().augments).slice(0, 3);
    return { options, swapped: [false, false, false], swappable: [true, true, true] };
  };

  it("the augment pick shows the shop clock with a live deadline, ticking with the head", () => {
    vi.useFakeTimers();
    const store = show(shopView({ offer: offerOf() }));
    act(() => {
      store.set({ deadline: performance.now() + 65_000 });
    });
    const dialog = at(bgTestid.augments);
    const dialogClock = within(dialog).getByTestId(bgTestid.clock);
    expect(screen.getAllByTestId(bgTestid.clock)).toHaveLength(2);
    expect(dialogClock.textContent).toContain("1:05");
    expect(dialogClock.textContent).toContain(formatClock(65_000));
    const headClock = screen.getAllByTestId(bgTestid.clock).find((clock) => !dialog.contains(clock));
    expect(headClock?.textContent).toBe(dialogClock.textContent);
    const before = dialogClock.textContent;
    act(() => {
      vi.advanceTimersByTime(1_000);
    });
    expect(within(at(bgTestid.augments)).getByTestId(bgTestid.clock).textContent).not.toBe(before);
    expect(within(at(bgTestid.augments)).getByTestId(bgTestid.clock).textContent).toBe(
      screen.getAllByTestId(bgTestid.clock).find((clock) => !at(bgTestid.augments).contains(clock))?.textContent,
    );
  });

  it("the find pick shows the shop clock with a live deadline, urgent with the head", () => {
    vi.useFakeTimers();
    const store = show(shopView({ finds: [{ options: [card(STEVEN)] }] }));
    act(() => {
      store.set({ deadline: performance.now() + 5_000 });
    });
    const dialog = at(bgTestid.find);
    const dialogClock = within(dialog).getByTestId(bgTestid.clock);
    expect(screen.getAllByTestId(bgTestid.clock)).toHaveLength(2);
    const headClock = screen.getAllByTestId(bgTestid.clock).find((clock) => !dialog.contains(clock));
    expect(dialogClock.textContent).toBe(headClock?.textContent);
    expect(dialogClock.dataset["urgent"]).toBe("true");
    expect(headClock?.dataset["urgent"]).toBe("true");
  });

  it("the hero sheet shows the shop clock with a live deadline", () => {
    vi.useFakeTimers();
    const base = shopView();
    const store = show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    act(() => {
      store.set({ deadline: performance.now() + 65_000 });
    });
    tap(bgTestid.heroInfo);
    const dialog = at(bgTestid.heroDialog);
    const dialogClock = within(dialog).getByTestId(bgTestid.clock);
    expect(screen.getAllByTestId(bgTestid.clock)).toHaveLength(2);
    expect(dialogClock.textContent).toContain("1:05");
    const headClock = screen.getAllByTestId(bgTestid.clock).find((clock) => !dialog.contains(clock));
    expect(headClock?.textContent).toBe(dialogClock.textContent);
  });

  it("covering dialogs show no clock without a deadline", () => {
    show(shopView({ offer: offerOf(), finds: [{ options: [card(STEVEN)] }] }));
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
    expect(within(at(bgTestid.augments)).queryByTestId(bgTestid.clock)).toBeNull();
    cleanup();
    show(shopView({ finds: [{ options: [card(STEVEN)] }] }));
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
    expect(within(at(bgTestid.find)).queryByTestId(bgTestid.clock)).toBeNull();
    cleanup();
    const base = shopView();
    show({ ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: "bg-hero-gary" } : seat)) });
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
    tap(bgTestid.heroInfo);
    expect(within(at(bgTestid.heroDialog)).queryByTestId(bgTestid.clock)).toBeNull();
    expect(screen.queryByTestId(bgTestid.clock)).toBeNull();
  });
});

describe("between shops", () => {
  it("draws the real fight's end from the fight, and goes on", () => {
    const { view, fight } = fightWhere((one) => one.parts?.left !== undefined && one.result.winner !== one.side);
    const store = testStore(view, fight);
    render(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );
    tap(bgTestid.skip);
    const end = at(bgTestid.fight);
    expect(within(end).getByRole("heading").textContent).toBe("You lost the fight");
    expect(end.textContent).toContain(`Against ${view.seats[fight.foe.seat]?.name ?? ""}`);
    expect(end.textContent).toContain(`You take ${String(fight.damage)} damage.`);
    tap(bgTestid.next);
    expect(store.nexts()).toBe(1);
  });

  it("a round without a fight says so", () => {
    const store = show({ ...shopView(), phase: "combat" });
    expect(within(at(bgTestid.fight)).getByRole("heading").textContent).toBe("No fight this round");
    tap(bgTestid.next);
    expect(store.nexts()).toBe(1);
  });

  it("the standings show how everyone's last fight went, and nothing of the round before in a combat", () => {
    const base = shopView();
    const result = (round: number, outcome: "won" | "lost" | "tied", damage = 0) => ({ round, foe: { seat: 1, ghost: false }, outcome, damage });
    const results = [[result(1, "lost", 2), result(2, "won", 4)], [result(2, "lost", 4)], [result(2, "tied")], [result(1, "won", 2)]];
    const view = { ...base, round: 3, seats: base.seats.map((seat) => ({ ...seat, results: results[seat.seat] ?? [] })) };
    show(view);
    const words = (seat: number): string => within(at(bgTestid.standing(seat))).getByRole("button").textContent ?? "";
    expect([0, 1, 2, 3].map((seat) => /(Won|Lost|Tied) the last fight/.exec(words(seat))?.[1])).toEqual(["Won", "Lost", "Tied", undefined]);
    expect(words(1)).toContain("Lost the last fight and took 4 damage");
    // In sight it is one tap away, in the tile's note.
    expect(screen.queryByTestId(bgTestid.note)).toBeNull();
    fireEvent.click(within(at(bgTestid.standing(1))).getByRole("button"));
    expect(at(bgTestid.note).textContent).toContain("Lost the last fight and took 4 damage");
    cleanup();
    show({ ...view, phase: "combat" });
    for (const seat of [0, 1, 2, 3]) expect(words(seat)).not.toContain("the last fight");
  });

  it("R9951000 a hero in the standings is hurt by the last fight's damage, not before its result is shown, and out with a place", () => {
    const base = shopView();
    const lost = [{ round: 2, foe: { seat: 1, ghost: false }, outcome: "lost" as const, damage: 4 }];
    // The last seat conceded: out, with Health left.
    const view = { ...base, round: 3, seats: base.seats.map((seat) => ({ ...seat, results: seat.seat === 1 ? lost : [], place: seat.seat === 7 ? 8 : null })) };
    const face = (seat: number): string | undefined => at(bgTestid.standing(seat)).querySelector<HTMLElement>(".bg-portrait")?.dataset["state"];
    show(view);
    expect([0, 1, 7].map(face)).toEqual(["idle", "hurt", "out"]);
    cleanup();
    show({ ...view, phase: "combat" });
    expect([0, 1, 7].map(face)).toEqual(["idle", "idle", "out"]);
  });
});

describe("augment and hero power icons", () => {
  const withHero = (id: string, own: Partial<BgView["own"]> = {}): BgView => {
    const base = shopView(own);
    return { ...base, seats: base.seats.map((seat) => (seat.seat === 0 ? { ...seat, hero: id } : seat)) };
  };

  it("the power's badge wears its price on a coin, and tells when it is spent, poor or next", () => {
    const power = (): HTMLElement => at(bgTestid.power);
    const heard = (): string => within(power()).getByText((_, el) => el?.className === "bg-heard").textContent;
    show(withHero("bg-hero-gary"));
    expect(power().dataset["state"]).toBe("usable");
    expect(power().querySelector(".bg-power__coin")?.textContent).toBe("1");
    expect(heard()).toBe("Four Flips, 1 gold");
    cleanup();

    // The crate computes the refusal; the view carries its sentence.
    show(withHero("bg-hero-zephrys", { powerUses: 3, powerRefusal: "Three Wishes is spent for this game." }));
    expect(power().dataset["state"]).toBe("unusable");
    // #10318: used up is said once, in a sentence of its own.
    expect(heard()).toBe("Three Wishes, 1 gold, Three Wishes is spent for this game.");
    fireEvent.focus(power());
    expect(at(bgTestid.iconPreview).querySelector(".bg-iconpreview__extra")?.textContent).toBe("Three Wishes is spent for this game.");
    cleanup();

    show(withHero("bg-hero-zephrys", { powerUses: 1, powerRefusal: "Not enough gold: this costs 1." }));
    fireEvent.focus(power());
    expect(at(bgTestid.iconPreview).querySelector(".bg-iconpreview__extra")?.textContent).toBe("2 uses left\nNot enough gold: this costs 1.");
    cleanup();

    show(withHero("bg-hero-gary", { gold: 0, powerRefusal: "Not enough gold: this costs 1." }));
    expect(power().dataset["state"]).toBe("unusable");
    fireEvent.focus(power());
    expect(screen.getByTestId(bgTestid.iconPreview).textContent).toContain("Not enough gold");
    cleanup();

    const round = shopView().round;
    show(withHero("bg-hero-the-felinors", { powerRound: round + 1, powerRefusal: "You can use your hero power again next round." }));
    expect(power().dataset["state"]).toBe("unusable");
    expect(power().textContent).toContain("Next round");
    fireEvent.focus(power());
    expect(screen.getByTestId(bgTestid.iconPreview).textContent).toContain("Usable again next round");
    cleanup();

    show(withHero("bg-hero-big-d-fender"));
    expect(power().dataset["state"]).toBe("passive");
    expect(power().querySelector(".bg-power__coin")).toBeNull();
    expect(heard()).toContain("Passive");
  });

  it("uses left and the next round are read on the badge", () => {
    show(withHero("bg-hero-zephrys", { powerUses: 1 }));
    expect(at(bgTestid.power).textContent).toContain("2 left");
    // Drawn only: the name says "2 uses left" itself.
    expect(within(at(bgTestid.power)).getByText("2 left").getAttribute("aria-hidden")).toBe("true");
    cleanup();
    const round = shopView().round;
    // #10556: the badge counts down in rounds, never naming the absolute round.
    show(withHero("bg-hero-drake-breeder", { powerRound: round + 3 }));
    expect(at(bgTestid.power).querySelector(".bg-power__left")?.textContent).toBe("In 3 rounds");
    cleanup();
    show(withHero("bg-hero-drake-breeder", { powerRound: round + 1 }));
    expect(at(bgTestid.power).querySelector(".bg-power__left")?.textContent).toBe("Next round");
  });

  it("the next opponent's power inspects from the standings", () => {
    const base = shopView();
    show({
      ...base,
      next: { seat: 2, ghost: false },
      seats: base.seats.map((seat) => (seat.seat === 2 ? { ...seat, hero: "bg-hero-gary" } : seat)),
    });
    const tile = within(at(bgTestid.standing(2))).getByRole("button");
    expect(tile.textContent).toContain("Four Flips, 1 gold");
    expect(tile.textContent).toContain("Flip 4 coins");
    fireEvent.click(tile);
    const note = at(bgTestid.note);
    expect(note.contains(screen.getByTestId(bgTestid.powerIcon("bg-hero-gary")))).toBe(true);
    expect(note.querySelector(".bg-power__svg")).not.toBeNull();
    expect(note.textContent).toContain("Four Flips");
    expect(note.textContent).toContain("Flip 4 coins");
  });

  it("the held augments stand by the hero, and read on hover", () => {
    show(shopView({ augments: ["bg-aug-rainy-day-jar"] }));
    const held = at(bgTestid.heldAugments);
    expect(held.getAttribute("aria-label")).toBe("Augments");
    const icon = screen.getByTestId(bgTestid.augmentIcon("bg-aug-rainy-day-jar"));
    expect(held.contains(icon)).toBe(true);
    expect(icon.getAttribute("aria-label")).toBe("Rainy Day Jar, Gold");
  });

  it.each([
    ["bg-aug-opening-gambit", { type: "firstStrikes" }],
    // Its number is the seat's own, not the content's.
    ["bg-aug-handyman", { type: "fallSummon", card: "felinorsvshumans-019-1", health: 16 }],
  ] as const)("%s lights while its perk's step plays", (id, perk) => {
    vi.useFakeTimers();
    const view = { ...shopView({ augments: [id] }), phase: "combat" as const };
    const fight = fightFrom({
      seed: "lit",
      p1: {
        units: [
          { card: "core-008", lane: 1 },
          { card: "core-008", lane: 2 },
        ],
        perks: [perk],
      },
      p2: { units: [{ card: "core-008", lane: 2 }] },
    });
    const store = testStore(view, fight);
    render(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );
    const lit = (): Element | null =>
      document.querySelector(`[data-testid="${bgTestid.augmentIcon(id)}"][data-lit="true"]`);
    expect(at(bgTestid.fightAugments)).toBeInTheDocument();
    expect(lit()).toBeNull();
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && lit() === null; ms += 100) {
      act(() => {
        vi.advanceTimersByTime(100);
      });
    }
    expect(lit()).not.toBeNull();
  });
});
