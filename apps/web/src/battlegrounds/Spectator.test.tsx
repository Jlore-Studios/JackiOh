// R9939000: out of a game that goes on, a living player's screen with the pop-up beside it. What the server sends, and
// that it takes nothing back, is crates/server/tests/actor/battlegrounds.rs's; where each part stands is measured by
// e2e/cypress/component/battlegrounds-spectator.cy.tsx.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, createEvent, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView } from "@jackioh/run";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import { parseSheet } from "../test/cssSheet.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { COMBAT_SEEN_MS } from "./config.ts";
import type { FinalScreenProps } from "./FinalScreen.tsx";
import { BattlegroundsContext, type BgWatched } from "./store.ts";
import { card, fightWhere, playedLobby, seenBy, shopView, spectating, testStore, type TestStore } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

const at = (testId: string): HTMLElement => screen.getByTestId(testId);

/** A shop with a warband on the board, from a later round of the played lobby. */
function theirShop(seat = 2): BgWatched {
  const { view } = fightWhere((fight) => fight.round > 4);
  const { own: round1 } = shopView();
  // Another round's shop, whose cards may share a number with the warband's.
  const { units, spell, backrow } = round1.shop;
  const apart = <Card extends BgCardView | null>(card: Card): Card => (card === null ? card : { ...card, uid: card.uid + 100_000 });
  const shop = { ...round1.shop, units: units.map(apart), spell: apart(spell), backrow: apart(backrow) };
  const own = { ...round1, shop, board: view.own.board, backrow: view.own.backrow };
  return { view: { ...view, seat, phase: "shop", own }, fight: null };
}

function show(watched: BgWatched, viewer: number, ways: FinalScreenProps = {}): TestStore {
  const table = spectating(watched, viewer);
  const store = testStore(table.view);
  store.set(table);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen {...ways} />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

/** The key as the browser would send it to what has the focus; whether its own move of the focus was called off. */
function press(key: string, shiftKey = false, repeat = false): boolean {
  const target = document.activeElement ?? document.body;
  const event = createEvent.keyDown(target, { key, shiftKey, repeat });
  fireEvent(target, event);
  return event.defaultPrevented;
}

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

describe("a watched shop", () => {
  it("R9939000 shows the watched player's name and board beside the pop-up", () => {
    const watched = theirShop();
    const onAgain = vi.fn();
    const onLeave = vi.fn();
    const store = show(watched, 0, { onAgain, onLeave });
    expect(at(bgTestid.watchName)).toHaveTextContent("Watching Player 3");
    expect(within(at(bgTestid.watchPanel)).getByRole("heading")).toHaveTextContent("Place 7 of 8");
    const shop = at(bgTestid.watchedShop);
    const fielded = [...watched.view.own.board, ...watched.view.own.backrow].filter((card) => card !== null);
    expect(fielded.length).toBeGreaterThan(1);
    for (const card of fielded) expect(within(shop).getByTestId(bgTestid.card(card.uid))).toBeInTheDocument();
    expect(at(bgTestid.standing(0))).toHaveTextContent("You");
    expect(at(bgTestid.standing(2))).not.toHaveTextContent("You");
    // Nothing to press but the pop-up's and the standings, whose tiles only say more, and not one of it is an action.
    const tiles = within(at(bgTestid.standings)).getAllByRole("button");
    expect(within(shop).getAllByRole("button")).toEqual(tiles);
    for (const tile of tiles) fireEvent.click(tile);
    for (const id of [bgTestid.watchNext, bgTestid.watchPrevious, bgTestid.again, bgTestid.leave]) fireEvent.click(at(id));
    expect(store.turns).toEqual(["next", "previous"]);
    expect([onAgain.mock.calls.length, onLeave.mock.calls.length]).toEqual([1, 1]);
    expect(store.acted).toEqual([]);
  });

  it("R9939000 follows the watched player's moves and whoever comes after them", () => {
    const watched = theirShop();
    const store = show(watched, 0);
    const [first] = watched.view.own.shop.units;
    if (first === undefined) throw new Error("an empty shop");
    const own = { ...watched.view.own, gold: 77, hand: [first], shop: { ...watched.view.own.shop, units: [] } };
    act(() => {
      store.set({ watching: { view: { ...watched.view, own }, fight: null } });
    });
    expect(at(bgTestid.gold)).toHaveTextContent("77 gold");
    expect(within(at(bgTestid.hand)).getByTestId(bgTestid.card(first.uid))).toBeInTheDocument();
    at(bgTestid.watchNext).focus();
    act(() => {
      store.set({ watching: { view: { ...watched.view, seat: 4 }, fight: null } });
    });
    expect(at(bgTestid.watchName)).toHaveTextContent("Watching Player 5");
    expect(at(bgTestid.watchNext)).toHaveFocus();
  });

/** A watched shop whose tavern the test sets by hand, and whose hand it sets too. */
function watchedWith(
  watched: BgWatched,
  shop: Partial<BgWatched["view"]["own"]["shop"]>,
  hand: BgWatched["view"]["own"]["hand"],
): BgWatched {
  return {
    view: { ...watched.view, own: { ...watched.view.own, shop: { ...watched.view.own.shop, ...shop }, hand } },
    fight: null,
  };
}

const watchedName = (watched: BgWatched): string => watched.view.seats[watched.view.seat]?.name ?? "";

describe("a watched tavern", () => {
  it("a watched bought-out tavern names its player and marks no data-closed", () => {
    const watched = theirShop();
    const name = watchedName(watched);
    show(watchedWith(watched, { units: [], spell: null, backrow: null, closed: false, frozen: false }, [card("bg-spikey-steven")]), 0);
    const empty = within(at(bgTestid.tavern)).getByText(`${name} bought everything here.`);
    expect(empty).toHaveClass("bg-empty");
    expect(empty).not.toHaveAttribute("data-closed");
  });

  it("a watched closed tavern reads closed and marks data-closed", () => {
    const watched = theirShop();
    show(watchedWith(watched, { units: [], spell: null, backrow: null, closed: true, frozen: false }, [card("bg-spikey-steven")]), 0);
    const empty = within(at(bgTestid.tavern)).getByText("The tavern is closed this round.");
    expect(empty).toHaveClass("bg-empty");
    expect(empty).toHaveAttribute("data-closed", "true");
  });

  it("a watched frozen tavern draws the frost marker", () => {
    const watched = theirShop();
    for (const frozen of [true, false]) {
      show(watchedWith(watched, { frozen }, watched.view.own.hand), 0);
      const tavern = at(bgTestid.tavern);
      expect(tavern.hasAttribute("data-frozen")).toBe(frozen);
      expect(tavern.querySelector(".bg-frost") !== null).toBe(frozen);
      cleanup();
    }
  });

  it("a watched tavern marks the gap before its wares like the shop", () => {
    const watched = theirShop();
    const hand = [card("bg-spikey-steven")];
    for (const [count, breaks] of [
      [5, false],
      [4, true],
      [1, true],
    ] as const) {
      const units = Array.from({ length: count }, () => card("bg-spikey-steven"));
      show(watchedWith(watched, { units, spell: card("bg-mana-well"), backrow: null, closed: false, frozen: false }, hand), 0);
      const gap = at(bgTestid.tavern).querySelector(".bg-tavern__gap");
      expect(gap).not.toBeNull();
      expect(gap?.hasAttribute("data-break")).toBe(breaks);
      cleanup();
    }
    for (const shop of [
      { units: [card("bg-spikey-steven")], spell: null, backrow: null },
      { units: [], spell: card("bg-mana-well"), backrow: null },
    ]) {
      show(watchedWith(watched, { ...shop, closed: false, frozen: false }, hand), 0);
      expect(at(bgTestid.tavern).querySelector(".bg-tavern__gap")).toBeNull();
      cleanup();
    }
  });

  it("a phone keeps a watched tavern in one row, so the gap's line break is off there", () => {
    const decl = (sheet: string, selector: string, name: string): string | undefined =>
      parseSheet(readFileSync(join(HERE, sheet), "utf8"))
        .rules.find((rule) => rule.media === "@media (max-width: 600px)" && rule.selectors.includes(selector))
        ?.decls.get(name);
    const gap = '.bg-tavern__gap[data-break="true"]';
    expect(decl("shop/shopRow.css", gap, "flex-basis")).toBe("100%");
    expect(decl("spectator.css", ".bg-shop--watched .bg-tavern", "flex-wrap")).toBe("nowrap");
    // A full-width gap in a row that cannot wrap would push the Units and the wares to its two edges.
    expect(decl("spectator.css", `.bg-shop--watched ${gap}`, "flex-basis")).toBe("auto");
  });
});

describe("a watched hand", () => {
  it("a watched empty hand keeps its outline and names its player", () => {
    const watched = theirShop();
    const name = watchedName(watched);
    show(watchedWith(watched, {}, []), 0);
    const hand = at(bgTestid.hand);
    expect(hand).toHaveAttribute("aria-label", `${name}'s hand`);
    const outline = within(hand).getByTestId(bgTestid.handEmpty);
    expect(outline.tagName).toBe("LI");
    expect(outline).toHaveClass("bg-hand-empty");
    expect(outline).toHaveTextContent("Hand empty");
    expect(outline).toHaveAttribute("aria-hidden", "true");
    expect(within(hand).getByText(`${name}'s hand is empty.`)).toHaveClass("bg-heard");
    // The outline is no card: nothing to press, drag or drop.
    expect(hand.querySelector(".bg-card")).toBeNull();
    expect(hand.querySelector("button")).toBeNull();
    expect(hand.querySelector("[data-bg-drop]")).toBeNull();
  });

  it("a watched hand with cards shows only its cards", () => {
    const watched = theirShop();
    const name = watchedName(watched);
    show(watchedWith(watched, {}, [card("bg-spikey-steven")]), 0);
    const hand = at(bgTestid.hand);
    expect(hand).toHaveAttribute("aria-label", `${name}'s hand`);
    expect(within(hand).queryByTestId(bgTestid.handEmpty)).toBeNull();
    expect(hand.querySelector(".bg-card")).not.toBeNull();
    expect(hand.querySelector("button")).toBeNull();
    expect(hand.querySelector("[data-bg-drop]")).toBeNull();
  });
});

describe("a watched hero pick", () => {
  it("says that a watched player is still picking a hero", () => {
    const { view } = theirShop();
    show({ view: { ...view, phase: "hero", round: 0 }, fight: null }, 0);
    expect(at(bgTestid.watchedShop)).toHaveTextContent("Player 3 is picking a hero");
    expect(at(bgTestid.watchPanel)).toBeInTheDocument();
  });
});

  it("R9261002 the end shows everyone's places, and nobody is watched any more", () => {
    const store = show(theirShop(), 0);
    act(() => {
      store.set({ view: seenBy(playedLobby().over, 0), watching: null });
    });
    expect(at(bgTestid.places)).toHaveFocus();
    expect(screen.queryByTestId(bgTestid.spectator)).toBeNull();
  });
});

describe("the keyboard", () => {
  it("R9939000 Tab switches players outside the pop-up and moves between its buttons inside it", () => {
    const store = show(theirShop(), 0, { onLeave: () => undefined });
    expect(at(bgTestid.watchPanel)).toHaveTextContent("Tab: next player. Enter: these buttons.");
    expect(press("Tab")).toBe(true);
    expect(press("Tab", true)).toBe(true);
    expect(store.turns).toEqual(["next", "previous"]);

    press("Enter");
    expect(at(bgTestid.watchPrevious)).toHaveFocus();
    expect(press("Tab")).toBe(false);
    expect(press("Tab", true)).toBe(false);
    expect(press("Enter"), "the button's own").toBe(false);
    expect(store.turns).toHaveLength(2);
  });

  it("R9939000 a held Tab or Enter is one press", () => {
    const store = show(theirShop(), 0, { onLeave: () => undefined });
    press("Tab");
    for (let n = 0; n < 30; n += 1) expect(press("Tab", false, true), "the focus stays").toBe(true);
    expect(store.turns).toEqual(["next"]);
    press("Enter");
    expect(at(bgTestid.watchPrevious)).toHaveFocus();
    // A keydown let through is a click on the button.
    expect(press("Enter", false, true)).toBe(true);
    expect(press("Enter")).toBe(false);
  });

  it("R9939000 leaves Tab to a dialog that is open, and to the browser's own shortcuts", () => {
    const store = show(theirShop(), 0);
    const target = document.body;
    fireEvent.keyDown(target, { key: "Tab", ctrlKey: true });
    const dialog = document.createElement("div");
    dialog.setAttribute("aria-modal", "true");
    document.body.append(dialog);
    fireEvent.keyDown(target, { key: "Tab" });
    dialog.remove();
    expect(store.turns).toEqual([]);
  });
});

describe("a watched fight", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  /** A seat that is in no part of `watched`'s fight. */
  const bystander = ({ view, fight }: BgWatched): number => view.seats.findIndex((_, seat) => seat !== view.seat && seat !== fight?.foe.seat);

  it("R9939000 plays a fight whose watched player is already Ready, and never sends Ready", () => {
    const fought = fightWhere((fight) => fight.result.winner !== "draw" && fight.result.winner !== fight.side && fight.parts?.left !== undefined);
    const ready: BgWatched = { ...fought, view: { ...fought.view, own: { ...fought.view.own, ready: true } } };
    const store = show(ready, bystander(ready));
    const name = ready.view.seats[ready.view.seat]?.name ?? "";
    expect(at(bgTestid.battle)).toBeInTheDocument();
    expect([...at(bgTestid.battle).querySelectorAll(".hero-seat")].map((seat) => seat.textContent)).toContain(name);
    expect(at(bgTestid.battle).querySelector(".game")).not.toHaveTextContent(/\bYou\b/);
    expect(at(bgTestid.standing(ready.view.seat))).not.toHaveTextContent(/\bYou\b/);
    expect(at(bgTestid.standing(bystander(ready)))).toHaveTextContent(/\bYou\b/);
    expect(at(bgTestid.watchPanel)).toBeInTheDocument();

    fireEvent.click(at(bgTestid.skip));
    act(() => vi.advanceTimersByTime(COMBAT_SEEN_MS * 3));
    expect(at(bgTestid.fight)).toHaveTextContent(`${name} lost the fight`);
    expect(at(bgTestid.fight)).toHaveTextContent(`${name} takes ${String(fought.fight.damage)} damage.`);
    expect(screen.queryByTestId(bgTestid.next)).toBeNull();
    expect(at(bgTestid.battle)).not.toHaveTextContent("Waiting for the others");
    expect(store.nexts()).toBe(0);
    expect(store.acted).toEqual([]);
  });

  it("R9939000 a watched player who is knocked out is named, and not the viewer", () => {
    const fought = fightWhere((fight) => fight.result.winner !== "draw" && fight.result.winner !== fight.side && (fight.parts?.left?.health ?? 1) <= 0);
    show(fought, bystander(fought));
    const name = fought.view.seats[fought.view.seat]?.name ?? "";
    fireEvent.click(at(bgTestid.skip));
    expect(at(bgTestid.fight)).toHaveTextContent(`${name} is knocked out`);
    expect(at(bgTestid.hit)).toHaveTextContent(`${name}. `);
  });

  it("R9939000 the viewer's own ghost is named as theirs", () => {
    const fought = fightWhere((fight) => fight.foe.ghost);
    show(fought, fought.fight.foe.seat);
    fireEvent.click(at(bgTestid.skip));
    expect(at(bgTestid.fight)).toHaveTextContent("Against your ghost");
  });
});

it("R9939000 no word or attribute of a ranked spectator's screen names a bot", () => {
  const fought = fightWhere(() => true);
  for (const watched of [theirShop(), fought]) {
    show(watched, watched.view.seat === 0 ? 1 : 0);
    expect(document.body.innerHTML).not.toMatch(/\b(bot|bots|computer|automated|strength)\b/i);
    cleanup();
  }
});
