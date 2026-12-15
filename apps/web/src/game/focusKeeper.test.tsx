// #7363's board, driven through `<Game/>`: R7363001's hidden h1, R7363002's focus keeper, R7363003's focus on open.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, MulliganView, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { closeInspect } from "../cards/index.ts";
import { __resetSettingsForTests } from "../settings/index.ts";
import { baseView, card, emptySide, pendingFor, unit } from "../test/fixtures.ts";
import { manualFrames, type ManualFrames } from "../test/frames.ts";
import { settle } from "../test/settle.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { FOCUS_HOME } from "./focusKeeper.ts";
import Game from "./Game.tsx";

const lookup = lookupFromDefs(CATALOG);
const END_TURN: ActionBody = { type: "endTurn" };
const playZone = (lane: number): ActionBody => ({ type: "play", instanceId: "h1", zone: { row: "units", lane } });

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  window.localStorage.clear();
  __resetSettingsForTests();
});

const el = (id: string): HTMLElement => screen.getByTestId(id);
const keyboard = (): void => {
  fireEvent.keyDown(document.body, { key: "Tab" });
};

function handView(hand: readonly string[], over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: hand.map((id) => card({ instanceId: id, defId: "core-008", cost: 1 })) }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    ...over,
  });
}

function renderGame(view: PlayerView, legal: readonly ActionBody[], onAction = vi.fn(), heading?: string) {
  const ui = (v: PlayerView, l: readonly ActionBody[]) => (
    <CatalogContext.Provider value={lookup}>
      <Game view={v} legal={l} onAction={onAction} {...(heading === undefined ? {} : { heading })} />
    </CatalogContext.Provider>
  );
  const out = render(ui(view, legal));
  return { onAction, rerender: (v: PlayerView, l: readonly ActionBody[]) => out.rerender(ui(v, l)) };
}

describe("R7363001 a board's one heading", () => {
  it("R7363001 a board given a heading draws it as the screen's one h1, hidden; one given none draws no h1", () => {
    renderGame(handView([]), [], vi.fn(), "Online match");
    const headings = screen.getAllByRole("heading", { level: 1 });
    expect(headings).toHaveLength(1);
    expect(headings[0]).toHaveTextContent("Online match");
    expect(headings[0]).toHaveClass("game-heading");
    cleanup();

    renderGame(handView([]), []);
    expect(screen.queryAllByRole("heading", { level: 1 })).toHaveLength(0);
  });
});

describe("R7363003 a play's zone and the mulligan take the focus", () => {
  it("R7363003 Enter on a hand card puts the focus on the first lit zone, and Tab walks the rest", () => {
    renderGame(handView(["h1", "h2"]), [playZone(3), playZone(4)]);
    keyboard();
    el("hand-card-h1").focus();
    fireEvent.keyDown(el("hand-card-h1"), { key: "Enter" });
    expect(el("prompt-modal")).toHaveAttribute("data-prompt-kind", "zone");
    const lit = [...document.querySelectorAll<HTMLElement>('[data-testid^="zone-"][tabindex="0"]')].map((zone) => zone.dataset.testid);
    expect(lit.sort()).toEqual(["zone-you-units-3", "zone-you-units-4"]);
    expect(document.activeElement).toBe(document.querySelector('[data-testid^="zone-"][tabindex="0"]'));
  });

  it("R7363003 a play begun by a tap or a drag keeps the focus where it was", () => {
    renderGame(handView(["h1", "h2"]), [playZone(3), playZone(4)]);
    fireEvent.pointerDown(el("hand-card-h1"));
    fireEvent.click(el("hand-card-h1"));
    expect(el("prompt-modal")).toHaveAttribute("data-prompt-kind", "zone");
    expect(document.activeElement).toBe(document.body);
  });

  it("R7363003 the mulligan opens with its first card focused, and that press only marks the card", () => {
    const hand = [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })];
    const mulligan: MulliganView = { youReady: false, opponentReady: false };
    const view = baseView({
      turn: 0,
      phase: "mulligan",
      you: emptySide("p1", { hand }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
      pending: pendingFor(
        "mulligan",
        hand.map((c) => ({ key: c.instanceId, label: c.defId, instanceId: c.instanceId })),
        { min: 0, max: hand.length, prompt: "Choose the cards to keep; the rest are returned and redrawn" },
      ),
      mulligan,
    });
    const { onAction } = renderGame(view, []);
    const first = el("prompt-option-h1");
    expect(document.activeElement).toBe(first);
    fireEvent.click(first);
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("R7363002 the focus never falls to the page", () => {
  // The keeper's second look waits a frame (the browser's own focus fix-up).
  let frames: ManualFrames;
  beforeEach(() => {
    frames = manualFrames();
  });
  afterEach(() => {
    frames.restore();
  });
  const settleFrame = async (): Promise<void> => {
    await settle();
    frames.flush();
    await settle();
  };

  it("R7363002 a card played by keyboard hands the focus back to the hand, on the card beside it", async () => {
    const { onAction, rerender } = renderGame(handView(["h1", "h2"]), [playZone(3), playZone(4)]);
    keyboard();
    el("hand-card-h1").focus();
    fireEvent.keyDown(el("hand-card-h1"), { key: "Enter" });
    const zone = document.activeElement as HTMLElement;
    const lane = Number(zone.dataset.lane);
    expect([3, 4]).toContain(lane);
    fireEvent.keyDown(zone, { key: "Enter" });
    expect(onAction).toHaveBeenCalledWith(playZone(lane));

    // The play lands: the card leaves the hand for the lane.
    const units = [null, null, null, null, null].map((_, at) => (at === lane - 1 ? unit("p1", { instanceId: "h1" }) : null));
    rerender(handView(["h2"], { you: emptySide("p1", { hand: [card({ instanceId: "h2", defId: "core-008", cost: 1 })], units }) }), []);
    await settleFrame();
    expect(document.activeElement).toBe(el("hand-card-h2"));
  });

  it("R7363002 End turn disabled under the keyboard puts the focus on the turn's place, named by whose turn it is", async () => {
    const { rerender } = renderGame(handView([]), [END_TURN]);
    keyboard();
    const endTurn = el("end-turn");
    expect(endTurn).not.toBeDisabled();
    endTurn.focus();

    rerender(handView([], { active: "p2" }), []);
    await settleFrame();
    expect(el("end-turn")).toBeDisabled();
    const place = document.activeElement as HTMLElement;
    expect(place.getAttribute(FOCUS_HOME)).toBe("turn");
    expect(place).toHaveAttribute("role", "group");
    expect(place).toHaveAttribute("aria-label", "Opponent's turn");
    expect(place).toHaveAttribute("tabindex", "-1");
  });

  it("R7363002 a pointer's focus is left where it was", async () => {
    const { rerender } = renderGame(handView([]), [END_TURN]);
    const endTurn = el("end-turn");
    fireEvent.pointerDown(endTurn);
    endTurn.focus();

    rerender(handView([], { active: "p2" }), []);
    await settleFrame();
    expect(document.activeElement?.getAttribute(FOCUS_HOME) ?? null).toBeNull();
  });
});
