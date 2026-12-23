// R5705000 (#5705): a Tradable hand card dragged onto the viewer's own Deck pile, through `<Game/>`.
// The drop sends the `trade` `legal` lists, exactly as the Trade control does (R1838000), or reports the
// engine's `tradeReason` and sends nothing (R3768000). jsdom's `elementsFromPoint` is stubbed, as in
// `drag-layer.test.tsx`; presses target elements and moves/releases target `window`. R8377000: with drag to
// play on, this drag is the only Trade; the Trade bar is drag to play off's.

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Game from "../../game/Game.tsx";
import { testid } from "../../game/contract.ts";
import { DRAG_THRESHOLD_PX, TRADE_DROP_TESTID } from "../../game/drag/model.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/index.ts";
import { baseView, card, emptySide, withEvents } from "../fixtures.ts";

const REASON = "No Trades left this turn";

/** t1 is Tradable (its trade listed, or refused with REASON); p1 plays alone; s1 is Tradable and plays. */
function tradeView(reason?: string): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "t1", defId: "meditative-053", cost: 1, tradable: true, ...(reason === undefined ? {} : { tradeReason: reason }) }),
        card({ instanceId: "p1c", defId: "core-005", cost: 1 }),
        card({ instanceId: "s1", defId: "core-005", cost: 1, tradable: true }),
      ],
    }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    trades: { cost: 0, left: reason === undefined ? 1 : 0 },
  });
}

const TRADE_T1: ActionBody = { type: "trade", instanceId: "t1" };
const TRADE_S1: ActionBody = { type: "trade", instanceId: "s1" };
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

function deck(): Element[] {
  return [el("library-count-you"), el(TRADE_DROP_TESTID)];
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

describe("R5705000 dragging a Tradable card onto your Deck Trades it", () => {
  it("R5705000 a card with a listed trade and no play lifts, lights your Deck (never the opponent's) and its drop there sends the trade once", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[TRADE_T1, PLAY_P1, { type: "endTurn" }]} onAction={onAction} />);

    expect(el(TRADE_DROP_TESTID)).not.toHaveAttribute("data-glow");
    lift(el("hand-card-t1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(el(TRADE_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
    expect(el("library-opponent")).not.toHaveAttribute("data-glow");

    dropOn(...deck());
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(TRADE_T1);
    expect(el(TRADE_DROP_TESTID)).not.toHaveAttribute("data-glow");
  });

  it("R5705000 a drop on the opponent's Deck sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[TRADE_T1]} onAction={onAction} />);
    lift(el("hand-card-t1"));
    dropOn(el("library-opponent"));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R5705000 a refused Trade (a tradeReason, no listed trade) leaves the Deck unlit; its drop there shows the reason and sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView(REASON)} legal={[PLAY_P1]} onAction={onAction} />);

    lift(el("hand-card-t1"));
    expect(el(TRADE_DROP_TESTID)).not.toHaveAttribute("data-glow");
    dropOn(...deck());
    expect(onAction).not.toHaveBeenCalled();
    expect(el("attack-reason")).toHaveTextContent(REASON);
  });

  it("R5705000 a card with neither a listed trade nor a tradeReason does not light the Deck, and its drop there sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[PLAY_P1]} onAction={onAction} />);

    lift(el("hand-card-p1c"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(el(TRADE_DROP_TESTID)).not.toHaveAttribute("data-glow");
    dropOn(...deck());
    // The Deck is no target of a plain play: a drop there is a free drop on the board, which casts it.
    expect(onAction.mock.calls).toEqual([[PLAY_P1]]);
  });

  it("R5705000 a Tradable card that also plays still plays when dropped on the board, the play unchanged", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[PLAY_S1, TRADE_S1]} onAction={onAction} />);

    lift(el("hand-card-s1"));
    expect(el(TRADE_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
    dropOn(el("board"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(PLAY_S1);
  });

  it("R8377000 with drag to play on, the card shows no Trade bar and the drag onto the Deck is its Trade", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[TRADE_T1]} onAction={onAction} />);
    fireEvent.pointerOver(el("hand-card-t1"), { pointerType: "mouse" });
    expect(screen.queryByTestId(testid.tradeBar)).toBeNull();
    lift(el("hand-card-t1"));
    dropOn(...deck());
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(TRADE_T1);
  });

  it("R5705000 with drag-to-play off, a press-and-move lifts nothing and the Deck stays unlit", () => {
    writeSettings({ dragToPlay: false });
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[TRADE_T1]} onAction={onAction} />);
    lift(el("hand-card-t1"));
    expect(document.documentElement).not.toHaveAttribute("data-dragging");
    expect(el(TRADE_DROP_TESTID)).not.toHaveAttribute("data-glow");
  });
});

describe("layer states 5962: a Trade lifted while a burst holds the board", () => {
  const OPENING: GameEvent[] = [{ type: "turnStarted", player: "p1", turn: 3 }];
  const HIT: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };

  afterEach(() => {
    vi.useRealTimers();
  });

  it("G28 a press on a card whose shown view gives a tradeReason lifts it while a burst holds the board, and its drop there shows the reason", () => {
    vi.useFakeTimers();
    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(tradeView(REASON), OPENING)} legal={[PLAY_P1]} onAction={onAction} />);
    rerender(<Game view={withEvents(tradeView(REASON), [...OPENING, HIT])} legal={[PLAY_P1]} onAction={onAction} />);
    expect(el("animation-queue")).toBeInTheDocument();

    lift(el("hand-card-t1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    dropOn(...deck());
    expect(onAction).not.toHaveBeenCalled();
    expect(el("attack-reason")).toHaveTextContent(REASON);
  });

  it("G8b a listed Trade lifted as a burst starts keeps the Deck lit, and its drop there sends the trade", () => {
    vi.useFakeTimers();
    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(tradeView(), OPENING)} legal={[TRADE_T1]} onAction={onAction} />);
    lift(el("hand-card-t1"));
    rerender(<Game view={withEvents(tradeView(), [...OPENING, HIT])} legal={[TRADE_T1]} onAction={onAction} />);
    expect(el("animation-queue")).toBeInTheDocument();
    expect(el(TRADE_DROP_TESTID)).toHaveAttribute("data-glow", "ready");

    dropOn(...deck());
    expect(onAction.mock.calls).toEqual([[TRADE_T1]]);
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
  });
});

describe("R8750000 the Deck wears the drop area while its Trade is listed", () => {
  const area = (): Element | null => el(TRADE_DROP_TESTID).querySelector(".pile-drop");

  it("R8750000 the Deck is marked for a listed trade, never a refused one, and the opponent's never is", () => {
    const onAction = vi.fn();
    const { rerender } = render(<Game view={tradeView()} legal={[TRADE_T1, PLAY_P1]} onAction={onAction} />);
    expect(area()).toBeNull();
    lift(el("hand-card-t1"));
    expect(area()).toHaveTextContent("Trade");
    expect(area()).toHaveAttribute("aria-hidden", "true");
    expect(el("library-opponent").querySelector(".pile-drop")).toBeNull();
    // A drop on the area is a drop on the Deck.
    const mark = area();
    if (mark === null) throw new Error("no drop area");
    dropOn(mark, el(TRADE_DROP_TESTID));
    expect(onAction.mock.calls).toEqual([[TRADE_T1]]);
    expect(area()).toBeNull();

    rerender(<Game view={tradeView(REASON)} legal={[PLAY_P1]} onAction={onAction} />);
    lift(el("hand-card-t1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(area()).toBeNull();
  });

  it("R8750000 a press begun inside the Deck's drop area takes no drop there until the pointer has left it", () => {
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[TRADE_T1]} onAction={onAction} />);
    /** Lifts t1 with the area over the press, then moves through `stops` and releases on the area. */
    const liftUnderTheArea = (...stops: { over: Element; y: number }[]): void => {
      lift(el("hand-card-t1"));
      const mark = area();
      if (mark === null) throw new Error("no drop area");
      mark.getBoundingClientRect = () => ({ left: 180, right: 260, top: 370, bottom: 420, width: 80, height: 50, x: 180, y: 370, toJSON: () => ({}) });
      for (const { over, y } of stops) {
        under = [over];
        fireEvent.pointerMove(window, { pointerId: POINTER, clientX: START.x, clientY: y });
      }
      under = [mark, el(TRADE_DROP_TESTID)];
      fireEvent.pointerMove(window, { pointerId: POINTER, clientX: START.x, clientY: 380 });
      fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: START.x, clientY: 380 });
    };

    liftUnderTheArea();
    expect(onAction).not.toHaveBeenCalled();
    liftUnderTheArea({ over: el("board"), y: 200 });
    expect(onAction.mock.calls).toEqual([[TRADE_T1]]);
  });
});

describe("R8750002 a click does not cast a card that may also be Traded", () => {
  it("R8750002 a click on a card with one aimed play and a trade sends nothing; a click on the target casts it", () => {
    const play: ActionBody = { type: "play", instanceId: "t1", targets: [{ pick: "hero", player: "p2" }] };
    const onAction = vi.fn();
    render(<Game view={tradeView()} legal={[play, TRADE_T1]} onAction={onAction} />);

    fireEvent.click(el("hand-card-t1"));
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.click(el("hero-opponent"));
    expect(onAction.mock.calls).toEqual([[play]]);
  });
});
