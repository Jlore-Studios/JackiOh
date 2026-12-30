// R9962002: what each surface of Battlegrounds wears of a seat's cosmetics, and what gives way. The looks themselves are
// cards/cosmetics.test.tsx's and the board's game/cosmetics.test.tsx's; here is whose look is where.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView, BgFightView, BgView } from "@jackioh/run";

import { DEFAULT_CARD_COSMETICS } from "../cards/cosmetics.ts";
import type { SeatLoadout } from "../cards/loadouts.ts";
import { pickIdOf } from "../cards/lookOf.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../cards/settings.ts";
import { LONG_PRESS_MS } from "../cards/inspect/index.ts";
import { INSPECT_EXTENDED } from "../cards/inspect/testids.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { COMBAT_STILL_MS } from "./config.ts";
import { bgContent } from "./content.ts";
import { devLoadouts } from "./devLoadouts.ts";
import { BattlegroundsContext } from "./store.ts";
import { card, fightFrom, playedLobby, seenBy, shopView, spectating, testStore, type TestStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

type Warband = BgFightView["input"]["p1"];

/**
 * A rewrite, whose picks are its original's (one offered a full art), a card that is its own, and a card set in the
 * backrow.
 */
const REWRITE = "bg-felinor-flagbearer";
const PLAIN = "bg-spikey-steven";
const WELL = "bg-mana-well";

const defOf = (id: string): string => {
  const { units, backrow } = bgContent();
  const def = units[id]?.def ?? backrow[id]?.def;
  if (def === undefined) throw new Error(`no ${id}`);
  return def;
};

const [MINE, THEIRS] = devLoadouts(2) as [SeatLoadout, SeatLoadout];
const everyone = (seats: number): SeatLoadout[] => devLoadouts(seats);

type Row = (BgCardView | null)[];
const lanes = (...cards: Row): Row => [...cards, ...Array.from<null>({ length: 5 - cards.length }).fill(null)];

function show(view: BgView, { fight = null, loadouts = everyone(8) }: { fight?: BgFightView | null; loadouts?: SeatLoadout[] | null } = {}): TestStore {
  const store = testStore(view, fight);
  store.set({ loadouts });
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

const at = (testId: string): HTMLElement => screen.getByTestId(testId);
/** The face of a card of the shop screen. */
function faceOf(root: HTMLElement): HTMLElement {
  const face = root.querySelector<HTMLElement>(".cf");
  if (face === null) throw new Error("no face");
  return face;
}
const worn = (face: HTMLElement): (string | undefined)[] => [face.dataset["cosmeticFoil"], face.dataset["finish"], face.dataset["frame"]];
const wears = ({ cards }: SeatLoadout, id: string): (string | undefined)[] => {
  const picks = cards[pickIdOf(defOf(id))];
  return [picks?.foil, picks?.finish, picks?.border];
};
const NOTHING = [undefined, undefined, undefined];

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.localStorage.clear();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  __resetSettingsForTests();
});

describe("R9962002 the shop", () => {
  it("R9962002 the viewer's cards wear their picks in the hand and on the lanes, a rewrite its original's", () => {
    expect(pickIdOf(defOf(REWRITE))).not.toBe(defOf(REWRITE));
    const [held, laid, set] = [card(REWRITE), card(REWRITE), card(WELL)];
    const own = card(PLAIN);
    show(shopView({ hand: [held, own], board: lanes(laid), backrow: lanes(set), slots: 1 }));
    for (const [one, id] of [[held, REWRITE], [own, PLAIN], [laid, REWRITE], [set, WELL]] as const) {
      expect(worn(faceOf(at(bgTestid.card(one.uid)))), id).toEqual(wears(MINE, id));
    }
  });

  it("R9962002 a card for sale, on offer or read whole in the tavern wears no look", () => {
    const [sale, found] = [card(REWRITE), card(REWRITE)];
    show(shopView({ shop: { ...shopView().own.shop, units: [sale] }, finds: [{ options: [found] }] }));
    expect(worn(faceOf(at(bgTestid.card(sale.uid))))).toEqual(NOTHING);
    expect(worn(faceOf(at(bgTestid.findCard(found.uid))))).toEqual(NOTHING);
    expect(faceOf(at(bgTestid.findCard(found.uid))).dataset["version"]).not.toBe("version-full-art");
  });

  it("R9962002 a card's own preview wears what the card does", () => {
    vi.useFakeTimers();
    const held = card(REWRITE);
    show(shopView({ hand: [held] }));
    fireEvent.pointerDown(at(bgTestid.card(held.uid)), { pointerType: "touch", pointerId: 1, button: 0, isPrimary: true });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    const faces = [...document.querySelectorAll<HTMLElement>(".cf")].filter((face) => face.closest(".bg-screen") === null);
    expect(faces.length).toBeGreaterThan(0);
    for (const face of faces) expect(worn(face)).toEqual(wears(MINE, REWRITE));
  });

  it("R9962002 a card dragged from the hand, a lane or a slot wears under the pointer what it did there, and one for sale nothing", () => {
    const { id: _id, ...hidden } = card(WELL);
    const [held, laid, sale] = [card(REWRITE), card(REWRITE), card(REWRITE)];
    show(shopView({ hand: [held], board: lanes(laid), backrow: lanes(hidden), slots: 1, shop: { ...shopView().own.shop, units: [sale] } }));
    const lifted = (uid: number): HTMLElement => {
      fireEvent.keyDown(window, { key: "Escape" });
      const pointer = { pointerId: 1, pointerType: "mouse", button: 0, isPrimary: true };
      fireEvent.pointerDown(at(bgTestid.card(uid)), { ...pointer, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(window, { ...pointer, clientX: 0, clientY: 200 });
      return at(bgTestid.ghost);
    };
    expect(worn(faceOf(lifted(held.uid)))).toEqual(wears(MINE, REWRITE));
    expect(faceOf(lifted(held.uid)).dataset["fullArt"]).toBeUndefined();
    expect(worn(faceOf(lifted(laid.uid)))).toEqual(wears(MINE, REWRITE));
    expect(lifted(hidden.uid).querySelector(".cf-back")?.getAttribute("data-card-back")).toBe(MINE.seat.cardBack);
    expect(worn(faceOf(lifted(sale.uid)))).toEqual(NOTHING);
  });

  it("R9962002 full art fills a lane's card and gives way to the frame, the tier and the words of a whole one", () => {
    const [held, laid] = [card(REWRITE), card(REWRITE)];
    show(shopView({ hand: [held], board: lanes(laid) }));
    expect(faceOf(at(bgTestid.card(laid.uid))).dataset["fullArt"]).toBe("true");
    const whole = faceOf(at(bgTestid.card(held.uid)));
    expect(whole.dataset["fullArt"]).toBeUndefined();
    expect(whole.dataset["fullArtTier"]).toBeUndefined();
    // It keeps the version's picture.
    expect(whole.dataset["version"]).toBe("version-full-art");
    expect(whole.querySelector(".cost-gem")?.getAttribute("data-tier")).toBe(String(bgContent().units[REWRITE]?.tier));
    expect(whole.querySelector(".card-text")?.textContent).toBe(bgContent().units[REWRITE]?.text);
  });

  it("R9962002 a Trap hidden from its own player wears their card back", () => {
    const { id: _id, ...hidden } = card(WELL);
    show(shopView({ backrow: lanes(hidden), slots: 1 }));
    expect(at(bgTestid.card(hidden.uid)).querySelector(".cf-back")?.getAttribute("data-card-back")).toBe(MINE.seat.cardBack);
  });

  it("R9962002 the tavern wears the viewer's playmat and backdrop, whatever the opponents' switch says", () => {
    writeCardSettings({ opponentCosmetics: false });
    show(shopView());
    expect(document.querySelector<HTMLElement>(".bg-mat")?.dataset["table"]).toBe(MINE.seat.table);
    expect(document.querySelector<HTMLElement>(".bg-shop .board-backdrop")?.dataset["backdrop"]).toBe(MINE.seat.field);
  });

  it("R9962002 with no loadout, or the defaults, nothing is worn", () => {
    for (const loadouts of [null, [{ seat: DEFAULT_CARD_COSMETICS, cards: {} }]]) {
      const [held, laid] = [card(REWRITE), card(REWRITE)];
      show(shopView({ hand: [held], board: lanes(laid) }), { loadouts });
      for (const one of [held, laid]) expect(worn(faceOf(at(bgTestid.card(one.uid))))).toEqual(NOTHING);
      expect(document.querySelector<HTMLElement>(".bg-mat")?.dataset["table"]).toBeUndefined();
      expect(document.querySelector(".board-backdrop")).toBeNull();
      cleanup();
    }
  });

  it("R9962002 R9235000 the board's plain looks draw the lanes plain and leave the hand", () => {
    writeCardSettings({ boardDefaultLooks: true });
    const [held, laid] = [card(REWRITE), card(REWRITE)];
    show(shopView({ hand: [held], board: lanes(laid) }));
    expect(worn(faceOf(at(bgTestid.card(laid.uid))))).toEqual(NOTHING);
    expect(worn(faceOf(at(bgTestid.card(held.uid))))).toEqual(wears(MINE, REWRITE));
  });

  it("R9962002 Reduce motion and Low graphics still the looks", () => {
    writeSettings({ reduceMotion: true, lowGraphics: true });
    const laid = card(REWRITE);
    show(shopView({ board: lanes(laid) }));
    expect(faceOf(at(bgTestid.card(laid.uid))).dataset["cosmeticMotion"]).toBe("static");
    expect(document.querySelectorAll(".board-backdrop-particle")).toHaveLength(0);
  });
});

/** A fight of `mine` against `theirs`, watched from either side of its board. */
function watched(side: "p1" | "p2", mine: Warband, theirs: Warband): BgFightView {
  const input = side === "p1" ? { seed: "wear", p1: mine, p2: theirs } : { seed: "wear", p1: theirs, p2: mine };
  return { ...fightFrom(input, side), foe: { seat: 3, ghost: false } };
}
const inCombat = (): BgView => ({ ...shopView(), phase: "combat" });
const half = (whose: "you" | "opponent"): HTMLElement[] => [...document.querySelectorAll<HTMLElement>(`.zone[data-side="${whose}"] .cf`)];

describe("R9962002 the fight", () => {
  const unit = (stats?: { attack: number; health: number }): Warband => ({
    units: [{ card: defOf(REWRITE), lane: 1, ...(stats === undefined ? {} : { stats }) }],
  });

  beforeEach(() => {
    vi.useFakeTimers();
  });

  it.each(["p1", "p2"] as const)("R9962002 each half wears its own side's cards, playmat and backdrop: %s", (side) => {
    show(inCombat(), { fight: watched(side, unit(), unit()) });
    expect(half("you").map(worn)).toEqual([wears(MINE, REWRITE)]);
    expect(half("opponent").map(worn)).toEqual([wears(THEIRS, REWRITE)]);
    const field = document.querySelector<HTMLElement>(".field");
    expect([field?.dataset["table"], field?.dataset["theirTable"]]).toEqual([MINE.seat.table, THEIRS.seat.table]);
    const board = document.querySelector<HTMLElement>(".board");
    expect([board?.dataset["backdrop"], board?.dataset["theirBackdrop"]]).toEqual([MINE.seat.field, THEIRS.seat.field]);
  });

  it("R9962002 a card's preview keeps its frame, tribe and words under full art, and its board face stays full art", () => {
    show(inCombat(), { fight: watched("p1", unit(), unit()) });
    const [laid] = half("you");
    if (laid === undefined) throw new Error("no card");
    expect(laid.dataset["fullArt"]).toBe("true");
    fireEvent.pointerDown(laid, { pointerType: "touch", pointerId: 1, button: 0, isPrimary: true });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS + 1);
    });
    const face = document.querySelector<HTMLElement>(".inspect-face .cf");
    expect(face?.dataset["version"]).toBe("version-full-art");
    expect(face?.dataset["fullArt"]).toBeUndefined();
    expect(face?.querySelector(".cost-gem")?.getAttribute("data-tier")).toBe(String(bgContent().units[REWRITE]?.tier));
    expect(face?.querySelector(".cf-tags")?.textContent).toContain("Feli");
    expect(face?.querySelector(".card-text")?.textContent).toBe(bgContent().units[REWRITE]?.text);
    // The words are on the card, so no panel says them again.
    expect(screen.queryByTestId(INSPECT_EXTENDED)).toBeNull();
  });

  it("R9962002 the opponents' switch off draws the other side in the defaults and leaves the viewer's", () => {
    writeCardSettings({ opponentCosmetics: false });
    show(inCombat(), { fight: watched("p2", unit(), unit()) });
    expect(half("you").map(worn)).toEqual([wears(MINE, REWRITE)]);
    expect(half("opponent").map(worn)).toEqual([NOTHING]);
    const field = document.querySelector<HTMLElement>(".field");
    expect([field?.dataset["table"], field?.dataset["theirTable"]]).toEqual([MINE.seat.table, undefined]);
  });

  it("R9962002 a face-down card wears its side's card back", () => {
    const trap = Object.values(bgContent().backrow).find(({ id }) => id === "bg-explosive-trap");
    const theirs: Warband = { ...unit(), backrow: [{ card: trap?.def ?? "", lane: 1 }] };
    show(inCombat(), { fight: watched("p1", unit(), theirs) });
    const backs = [...document.querySelectorAll('.zone[data-side="opponent"] .cf-back')].map((back) => back.getAttribute("data-card-back"));
    expect(backs).toEqual([THEIRS.seat.cardBack]);
  });

  it("R9962002 a launched Starship wears its owner's hull", () => {
    const fleet = (): Warband => ({ ...unit({ attack: 5, health: 1 }), starship: Array.from({ length: 3 }, () => ({ defId: defOf("bg-salvage-tug") })) });
    show(inCombat(), { fight: watched("p1", fleet(), fleet()) });
    const hulls = (whose: string): (string | null)[] =>
      [...document.querySelectorAll(`.zone[data-side="${whose}"] .cf-art[data-art-design]`)].map((art) => art.getAttribute("data-art-design"));
    const seen = { you: new Set<string | null>(), opponent: new Set<string | null>() };
    for (let step = 0; step < 60 && screen.queryByTestId(bgTestid.battle) !== null; step += 1) {
      for (const whose of ["you", "opponent"] as const) for (const hull of hulls(whose)) if (hull !== "shipyard") seen[whose].add(hull);
      act(() => {
        vi.advanceTimersByTime(COMBAT_STILL_MS);
      });
    }
    expect([...seen.you]).toEqual([MINE.seat.starshipHull.replace("starship-hull-", "")]);
    expect([...seen.opponent]).toEqual([THEIRS.seat.starshipHull.replace("starship-hull-", "")]);
  });
});

describe("R9962002 a player who is watched", () => {
  function watch(view: BgView, fight: BgFightView | null = null): void {
    const table = spectating({ view: { ...view, seat: 1 }, fight }, 0);
    const store = testStore(table.view);
    store.set({ ...table, loadouts: everyone(8) });
    render(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );
  }

  it.each([true, false])("R9962002 their tavern wears their picks, with the opponents' switch %s, and what is for sale none", (shown) => {
    writeCardSettings({ opponentCosmetics: shown });
    const { id: _id, ...hidden } = card(WELL);
    const [held, laid, sale] = [card(REWRITE), card(REWRITE), card(REWRITE)];
    const { shop } = shopView().own;
    watch(shopView({ hand: [held], board: lanes(laid), backrow: lanes(hidden), slots: 1, shop: { ...shop, units: [sale] } }));
    for (const one of [held, laid]) expect(worn(faceOf(at(bgTestid.card(one.uid))))).toEqual(wears(THEIRS, REWRITE));
    expect(faceOf(at(bgTestid.card(held.uid))).dataset["fullArt"]).toBeUndefined();
    expect(worn(faceOf(at(bgTestid.card(sale.uid))))).toEqual(NOTHING);
    expect(at(bgTestid.card(hidden.uid)).querySelector(".cf-back")?.getAttribute("data-card-back")).toBe(THEIRS.seat.cardBack);
    expect(document.querySelector<HTMLElement>(".bg-mat")?.dataset["table"]).toBe(THEIRS.seat.table);
    expect(document.querySelector<HTMLElement>(".bg-shop .board-backdrop")?.dataset["backdrop"]).toBe(THEIRS.seat.field);
  });

  it("R9962002 their fight wears their picks on their half", () => {
    vi.useFakeTimers();
    const unit: Warband = { units: [{ card: defOf(REWRITE), lane: 1 }] };
    watch(inCombat(), { ...watched("p1", unit, unit), foe: { seat: 0, ghost: true } });
    expect(half("you").map(worn)).toEqual([wears(THEIRS, REWRITE)]);
    expect(half("opponent").map(worn)).toEqual([wears(MINE, REWRITE)]);
  });
});

describe("R9962002 the final places", () => {
  const over = (): BgView => seenBy(playedLobby().over, 0);
  const warband = (seat: number): HTMLElement[] => [...within(at(bgTestid.placed(seat))).queryAllByRole("img")].flatMap((one) => [...one.querySelectorAll<HTMLElement>(".cf")]);

  it("R9962002 every seat's last warband wears that seat's picks, and the switch leaves the viewer's own", () => {
    for (const shown of [true, false]) {
      writeCardSettings({ opponentCosmetics: shown });
      show(over());
      const [mine, theirs] = [warband(0), [1, 2, 3].flatMap(warband)];
      // A Radiant copy keeps its own gold, whoever's it is.
      const isRadiant = (face: HTMLElement): boolean => face.dataset["radiantFace"] === "true";
      const plain = (faces: HTMLElement[]): number => faces.filter((face) => !isRadiant(face)).length;
      expect(Math.min(plain(mine), plain(theirs))).toBeGreaterThan(0);
      const framed = ({ cards }: SeatLoadout): (string | undefined)[] => {
        const picks = cards[pickIdOf(defOf(REWRITE))];
        return [picks?.finish, picks?.border];
      };
      const none = [undefined, undefined];
      for (const face of mine) expect(worn(face).slice(1)).toEqual(isRadiant(face) ? none : framed(MINE));
      for (const face of theirs) expect(worn(face).slice(1)).toEqual(shown && !isRadiant(face) ? framed(THEIRS) : none);
      cleanup();
    }
  });
});
