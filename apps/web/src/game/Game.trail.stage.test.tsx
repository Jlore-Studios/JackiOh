// R10440001: the board steps on as each entry ends, and the next entry's stage effects (its lunge's aim, its
// stand-in, the hand card it hides) begin in the same moment. They must outlast that step.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { FX_LUNGE_CONTACT_AT } from "../fx/constants.ts";
import { resetFxSettingsForTests } from "../fx/settings.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, unit, withEvents } from "../test/fixtures.ts";
import { ANIMATIONS } from "./animations.ts";
import { testid } from "./contract.ts";
import Game from "./Game.tsx";

const MINE = unit("p1", { instanceId: "a1" });
const NEW = unit("p1", { instanceId: "a2" });
const FOE = unit("p2", { instanceId: "e1" });
const CARD = card({ instanceId: "h1" });

const healed: GameEvent = { type: "healed", targetId: "hero-p1", amount: 1 };
const attack = (attackerId: string): GameEvent => ({ type: "attackDeclared", attackerId, targetId: "e1", forced: false });
const hit: GameEvent = { type: "damage", sourceId: "a1", targetId: "e1", amount: 1, combat: true };
const hook: GameEvent = { type: "hookResolving", sourceId: "a1", defId: MINE.defId, controller: "p1", hook: "whenAttacks" };
const played: GameEvent = { type: "cardPlayed", player: "p1", instanceId: "h1", defId: CARD.defId, costPaid: 1 };
const lands: GameEvent = { type: "summoned", player: "p1", instanceId: "h1", defId: CARD.defId, row: "units", lane: 3 };

function board(units: PlayerView["you"]["units"], events: GameEvent[]): PlayerView {
  return withEvents(baseView({ you: emptySide("p1", { units, hand: [CARD] }), opponent: emptySide("p2", { units: [null, FOE, null, null, null] }) }), events);
}

/** Every element where its place in the page puts it, so no two share a box. */
function boxOf(this: Element): DOMRect {
  const at = [...document.querySelectorAll("*")].indexOf(this);
  return new DOMRect(at * 7, at * 11, 60, 80);
}

/** Draws `views` one after another, then plays on for `ms`. */
function drawn(views: PlayerView[], ms: number): HTMLElement {
  const tree = (view: PlayerView) => withCatalog(<Game view={view} legal={[]} onAction={() => undefined} />);
  const [first, ...rest] = views as [PlayerView, ...PlayerView[]];
  const { rerender, container } = render(tree(first));
  for (const view of rest) rerender(tree(view));
  act(() => {
    vi.advanceTimersByTime(ms);
  });
  return container;
}

const aimOf = (id: string): string[] => {
  const drawnCard = screen.getByTestId(testid.card(id));
  expect(drawnCard.getAttribute("data-animating"), `${id} is attacking`).toBe("attackDeclared");
  return ["x", "y"].map((axis) => drawnCard.style.getPropertyValue(`--fx-lunge-${axis}`));
};

beforeEach(() => {
  vi.useFakeTimers();
  resetFxSettingsForTests();
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(boxOf);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  window.localStorage.clear();
  __resetSettingsForTests();
});

const STANDING = [MINE, null, null, null, null];
const AFTER_HEAL = ANIMATIONS.healed.durationMs;

describe("R10440001 a board that steps on leaves the next entry's stage effects alone", () => {
  it("R10440001 an attack after a step of its trail keeps its aim", () => {
    const after = { ...board(STANDING, [healed, attack("a1"), hit]), trail: [{ at: 1, undo: {} }] };
    drawn([board(STANDING, []), after], AFTER_HEAL);
    for (const aim of aimOf("a1")) expect(aim).toMatch(/^-?\d+\.\dpx$/);
  });

  it("R10440001 so does one in a view queued behind another", () => {
    drawn([board(STANDING, []), board(STANDING, [healed]), board(STANDING, [healed, attack("a1"), hit])], AFTER_HEAL);
    for (const aim of aimOf("a1")) expect(aim).toMatch(/^-?\d+\.\dpx$/);
  });

  it("R10440001 a Unit the step itself brought is aimed too", () => {
    const after = { ...board([MINE, NEW, null, null, null], [healed, attack("a2"), hit]), trail: [{ at: 1, undo: {} }] };
    drawn([board(STANDING, []), after], AFTER_HEAL);
    for (const aim of aimOf("a2")) expect(aim).toMatch(/^-?\d+\.\dpx$/);
  });

  it("R10440001 a Unit played after a step keeps its stand-in and its hidden hand card, until the board has it", () => {
    const landed = unit("p1", { instanceId: "h1", defId: CARD.defId });
    const last = board([MINE, null, landed, null, null], [healed, played, lands]);
    const after: PlayerView = {
      ...last,
      you: { ...last.you, hand: [] },
      trail: [{ at: 1, undo: { within: { you: { set: { hand: [CARD] }, within: { units: { set: { "2": null } } } } } } }],
    };
    const container = drawn([board(STANDING, []), after], AFTER_HEAL);
    expect(container.querySelectorAll(".fx-hold")).toHaveLength(1);
    expect(screen.getByTestId("hand-card-h1").getAttribute("data-fx-concealed")).toBe("now");
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(container.querySelectorAll(".fx-hold")).toHaveLength(0);
    expect(screen.getByTestId(testid.card("h1"))).toBeInTheDocument();
  });

  it.each([
    ["the hit", [attack("a1"), hit], 1],
    ["a hook's marker before the hit", [attack("a1"), hook, hit], 2],
  ] as const)("R10440001 a lunge still flying home as a step shows under %s keeps its aim until it is home", (_, events, at) => {
    const after = { ...board(STANDING, [...events]), trail: [{ at, undo: {} }] };
    drawn([board(STANDING, []), after], 0);
    const attacker = screen.getByTestId(testid.card("a1"));
    const lunging = (): boolean => attacker.getAttribute("data-animating") === "attackDeclared";
    const aim = aimOf("a1");
    for (const part of aim) expect(part).toMatch(/^-?\d+\.\dpx$/);
    let ms = 0;
    for (; lunging() && ms < 2_000; ms += 10) {
      expect(aimOf("a1"), `${String(ms)} ms in`).toEqual(aim);
      act(() => {
        vi.advanceTimersByTime(10);
      });
    }
    expect(ms).toBeGreaterThan(Math.round(FX_LUNGE_CONTACT_AT * ANIMATIONS.attackDeclared.durationMs));
    expect(lunging()).toBe(false);
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(attacker.style.getPropertyValue("--fx-lunge-x")).toBe("");
  });
});
