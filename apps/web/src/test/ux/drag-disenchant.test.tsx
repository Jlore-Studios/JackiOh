// R7760023 (#7760): a hand card with Disenchant dragged onto the viewer's own Graveyard pile, through `<Game/>`.
// The drop sends the `disenchant` `legal` lists (R7760020), or reports the engine's `disenchantReason` and
// sends nothing, as a Trade dropped on the Deck does (R5705000, `drag-trade.test.tsx`). jsdom's
// `elementsFromPoint` is stubbed, as there; presses target elements and moves/releases target `window`.

import type { ActionBody, PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Game from "../../game/Game.tsx";
import { DISENCHANT_DROP_TESTID, DRAG_THRESHOLD_PX } from "../../game/drag/model.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/index.ts";
import { baseView, card, emptySide } from "../fixtures.ts";

const REASON = "Only in your main phase";

/** d1 has Disenchant (its disenchant listed, or refused with REASON); p1c plays alone; s1 has Disenchant and plays. */
function disenchantView(reason?: string): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "d1", defId: "core-005", cost: 1, disenchantable: true, ...(reason === undefined ? {} : { disenchantReason: reason }) }),
        card({ instanceId: "p1c", defId: "core-005", cost: 1 }),
        card({ instanceId: "s1", defId: "core-005", cost: 1, disenchantable: true }),
      ],
    }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
  });
}

const DISENCHANT_D1: ActionBody = { type: "disenchant", instanceId: "d1" };
const DISENCHANT_S1: ActionBody = { type: "disenchant", instanceId: "s1" };
const PLAY_P1: ActionBody = { type: "play", instanceId: "p1c" };
const PLAY_S1: ActionBody = { type: "play", instanceId: "s1" };

const POINTER = 1;
const START = { x: 200, y: 400 };
let under: Element[] = [];

const el = (id: string): HTMLElement => screen.getByTestId(id);

function lift(source: Element): void {
  under = [source];
  fireEvent.pointerDown(source, { pointerId: POINTER, button: 0, clientX: START.x, clientY: START.y });
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: START.x, clientY: START.y - DRAG_THRESHOLD_PX });
}

function dropOn(...stack: Element[]): void {
  under = stack;
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: START.x, clientY: START.y - 40 });
  fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: START.x, clientY: START.y - 40 });
}

function graveyard(): Element[] {
  return [el("graveyard-count-you"), el(DISENCHANT_DROP_TESTID)];
}

beforeEach(() => {
  under = [];
  document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
});

afterEach(() => {
  cleanup();
  delete (document as Partial<Document>).elementsFromPoint;
  document.documentElement.removeAttribute("data-dragging");
  localStorage.clear();
  __resetSettingsForTests();
});

describe("R7760023 dragging a card with Disenchant onto your Graveyard Disenchants it", () => {
  it("R7760023 a card with a listed disenchant and no play lifts, lights your Graveyard (never the opponent's) and its drop there sends the disenchant once", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1, PLAY_P1, { type: "endTurn" }]} onAction={onAction} />);

    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
    lift(el("hand-card-d1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(el(DISENCHANT_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
    expect(el("graveyard-opponent")).not.toHaveAttribute("data-glow");
    // The Deck is the Trade's, not the Disenchant's.
    expect(el("library-you")).not.toHaveAttribute("data-glow");

    dropOn(...graveyard());
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(DISENCHANT_D1);
    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
  });

  it("R7760023 a drop on the opponent's Graveyard sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1]} onAction={onAction} />);
    lift(el("hand-card-d1"));
    dropOn(el("graveyard-count-opponent"), el("graveyard-opponent"));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R7760023 a refused Disenchant (a disenchantReason, no listed disenchant) leaves the Graveyard unlit; its drop there shows the reason and sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView(REASON)} legal={[PLAY_P1]} onAction={onAction} />);

    lift(el("hand-card-d1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
    dropOn(...graveyard());
    expect(onAction).not.toHaveBeenCalled();
    expect(el("attack-reason")).toHaveTextContent(REASON);
  });

  it("R7760023 a card with neither a listed disenchant nor a disenchantReason does not light the Graveyard, and its drop there sends no disenchant", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[PLAY_P1]} onAction={onAction} />);

    lift(el("hand-card-p1c"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
    dropOn(...graveyard());
    // The Graveyard is no target of a plain play: a drop there is a free drop on the board, which casts it.
    expect(onAction.mock.calls).toEqual([[PLAY_P1]]);
  });

  it("R7760023 a card with Disenchant that also plays still plays when dropped on the board, the play unchanged", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[PLAY_S1, DISENCHANT_S1]} onAction={onAction} />);

    lift(el("hand-card-s1"));
    expect(el(DISENCHANT_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
    dropOn(el("board"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(PLAY_S1);
  });

  it("R7760023 a card with Disenchant that also plays is Disenchanted when dropped on your Graveyard", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[PLAY_S1, DISENCHANT_S1]} onAction={onAction} />);

    lift(el("hand-card-s1"));
    dropOn(...graveyard());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_S1]]);
  });

  it("R7760023 with drag-to-play off, a press-and-move lifts nothing and the Graveyard stays unlit", () => {
    writeSettings({ dragToPlay: false });
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1]} onAction={onAction} />);
    lift(el("hand-card-d1"));
    expect(document.documentElement).not.toHaveAttribute("data-dragging");
    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
  });
});
