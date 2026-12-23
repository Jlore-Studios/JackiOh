// R7760023 (#7760): a Disenchant card dropped on the viewer's Graveyard sends its `disenchant` (R7760020) or
// shows `disenchantReason`, as drag-trade.test.tsx's Trade does (R5705000); `elementsFromPoint` is stubbed.

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Game from "../../game/Game.tsx";
import { DISENCHANT_DROP_TESTID, DRAG_THRESHOLD_PX } from "../../game/drag/model.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/index.ts";
import { testid } from "../../game/contract.ts";
import { baseView, card, emptySide, unit, withEvents } from "../fixtures.ts";

const REASON = "Only in your main phase";

/** d1 has Disenchant (listed, or refused with REASON); p1c only plays; s1 does both. */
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
    // For a plain play the Graveyard is the board: a drop there casts it.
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

describe("layer states 8870: a Disenchant lifted while a burst holds the board", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("G28 a press on a card whose shown view gives a disenchantReason lifts it while a burst holds the board, and its drop there shows the reason", () => {
    vi.useFakeTimers();
    const opening: GameEvent[] = [{ type: "turnStarted", player: "p1", turn: 3 }];
    const hit: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };
    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(disenchantView(REASON), opening)} legal={[PLAY_P1]} onAction={onAction} />);
    rerender(<Game view={withEvents(disenchantView(REASON), [...opening, hit])} legal={[PLAY_P1]} onAction={onAction} />);
    expect(el("animation-queue")).toBeInTheDocument();

    lift(el("hand-card-d1"));
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    dropOn(...graveyard());
    expect(onAction).not.toHaveBeenCalled();
    expect(el("attack-reason")).toHaveTextContent(REASON);
  });
});

/** Point at a hand card as a mouse does, the bar's own trigger (cardBar.ts). */
function pointAt(instanceId: string): void {
  fireEvent.pointerOver(el(testid.handCard(instanceId)), { pointerType: "mouse" });
  act(() => {
    vi.advanceTimersByTime(0);
  });
}

describe("R8538000 with drag to play off, the bar is the way to Disenchant", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    writeSettings({ dragToPlay: false });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("R8538000 a card with a listed disenchant shows the bar; its button sends that disenchant once", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1, PLAY_P1, { type: "endTurn" }]} onAction={onAction} />);
    pointAt("d1");
    expect(el(testid.tradeBar)).toBeTruthy();
    const button = el(testid.disenchant("d1"));
    expect(button).toHaveAttribute("data-legal", "true");
    expect(button).not.toHaveAttribute("aria-disabled");
    expect(button.textContent).toContain("Disenchant");
    fireEvent.click(button);
    expect(onAction.mock.calls).toEqual([[DISENCHANT_D1]]);
  });

  it("R8538000 a card with only a disenchantReason shows the button greyed; a press shows the reason and sends nothing", () => {
    const onAction = vi.fn();
    render(<Game view={disenchantView(REASON)} legal={[PLAY_P1]} onAction={onAction} />);
    pointAt("d1");
    const button = el(testid.disenchant("d1"));
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).toHaveAttribute("data-legal", "false");
    expect(button.title).toBe(REASON);
    expect(screen.queryByTestId("attack-reason")).toBeNull();
    fireEvent.click(button);
    expect(el("attack-reason")).toHaveTextContent(REASON);
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R8538000 a card with no Disenchant on offer gets no bar", () => {
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1, PLAY_P1]} onAction={vi.fn()} />);
    pointAt("p1c");
    expect(screen.queryByTestId(testid.tradeBar)).toBeNull();
    expect(screen.queryByTestId(testid.disenchant("p1c"))).toBeNull();
  });

  it("R8538000 a card that is Tradable and Disenchantable shows both buttons in the one bar, each sending its own action", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "b1", defId: "core-005", cost: 1, tradable: true, disenchantable: true })],
      }),
      trades: { cost: 0, left: 1 },
    });
    const trade: ActionBody = { type: "trade", instanceId: "b1" };
    const disenchant: ActionBody = { type: "disenchant", instanceId: "b1" };
    const onAction = vi.fn();
    render(<Game view={view} legal={[trade, disenchant]} onAction={onAction} />);
    pointAt("b1");
    expect(screen.getAllByTestId(testid.tradeBar)).toHaveLength(1);
    fireEvent.click(el(testid.disenchant("b1")));
    expect(onAction.mock.calls).toEqual([[disenchant]]);
    pointAt("b1");
    fireEvent.click(el(testid.trade("b1")));
    expect(onAction.mock.calls).toEqual([[disenchant], [trade]]);
  });

  it("R8538000 with drag to play on there is no bar and the drag onto the graveyard still Disenchants", () => {
    writeSettings({ dragToPlay: true });
    const onAction = vi.fn();
    render(<Game view={disenchantView()} legal={[DISENCHANT_D1]} onAction={onAction} />);
    pointAt("d1");
    expect(screen.queryByTestId(testid.tradeBar)).toBeNull();
    expect(screen.queryByTestId(testid.disenchant("d1"))).toBeNull();
    lift(el("hand-card-d1"));
    dropOn(...graveyard());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_D1]]);
  });
});

// R8750000: a card whose play is aimed (the arrow drag).

/** t1 aims at the opponent's units e1 and e2 and prints no Disenchant of its own; p1c only plays. */
function aimedView(options: { graveyard?: boolean; reason?: string; playReason?: string } = {}): PlayerView {
  const { graveyard = false, reason, playReason } = options;
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({
          instanceId: "t1",
          defId: "core-005",
          cost: 1,
          disenchantable: true,
          ...(reason === undefined ? {} : { disenchantReason: reason }),
          ...(playReason === undefined ? {} : { playReason }),
        }),
        card({ instanceId: "p1c", defId: "core-005", cost: 1 }),
      ],
      graveyard: graveyard ? [card({ instanceId: "g1", defId: "core-005" })] : [],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), unit("p2", { instanceId: "e2" }), null, null, null],
    }),
  });
}

const aim = (instanceId: string, extra: object = {}): ActionBody => ({
  type: "play",
  instanceId: "t1",
  targets: [{ pick: "instance", instanceId }],
  ...extra,
});
const DISENCHANT_T1: ActionBody = { type: "disenchant", instanceId: "t1" };
const TARGETS = [
  { many: "one target", ids: ["e1"] },
  { many: "several targets", ids: ["e1", "e2"] },
] as const;

const mark = (): Element | null => el(DISENCHANT_DROP_TESTID).querySelector(".pile-drop");

/** The stack over the middle of the Graveyard's drop area. */
function onMark(): Element[] {
  const area = mark();
  if (area === null) throw new Error("no drop area");
  return [area, el(DISENCHANT_DROP_TESTID)];
}

describe("R8750000 a targeted card is Disenchanted by dragging its arrow onto your Graveyard", () => {
  it.each(TARGETS.flatMap((targets) => [false, true].map((graveyard) => ({ ...targets, graveyard }))))(
    "R8750000 a targeted card draws the arrow, marks your Graveyard and is Disenchanted there ($many, graveyard filled: $graveyard)",
    ({ ids, graveyard }) => {
      const onAction = vi.fn();
      render(<Game view={aimedView({ graveyard })} legal={[...ids.map((id) => aim(id)), DISENCHANT_T1]} onAction={onAction} />);

      expect(mark()).toBeNull();
      lift(el("hand-card-t1"));
      expect(screen.getByTestId("drag-arrow")).toBeTruthy();
      expect(el(DISENCHANT_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
      expect(mark()).toHaveTextContent("Disenchant");
      expect(el("graveyard-opponent").querySelector(".pile-drop")).toBeNull();

      dropOn(...onMark());
      expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);
      expect(mark()).toBeNull();
    },
  );

  it.each(TARGETS)(
    "R8750000 a drop on a legal target plays it; empty board and the opponent's Graveyard send nothing ($many)",
    ({ ids }) => {
      const onAction = vi.fn();
      render(<Game view={aimedView()} legal={[...ids.map((id) => aim(id)), DISENCHANT_T1]} onAction={onAction} />);

      lift(el("hand-card-t1"));
      dropOn(el("board"));
      lift(el("hand-card-t1"));
      dropOn(el("graveyard-count-opponent"), el("graveyard-opponent"), el("board"));
      expect(onAction).not.toHaveBeenCalled();

      lift(el("hand-card-t1"));
      dropOn(el("card-e1"));
      expect(onAction.mock.calls).toEqual([[aim("e1")]]);
    },
  );

  it("R8750000 a targeted card with only a disenchantReason leaves the Graveyard unmarked and shows the reason", () => {
    const onAction = vi.fn();
    render(<Game view={aimedView({ reason: REASON })} legal={[aim("e1"), aim("e2")]} onAction={onAction} />);

    lift(el("hand-card-t1"));
    expect(mark()).toBeNull();
    expect(el(DISENCHANT_DROP_TESTID)).not.toHaveAttribute("data-glow");
    dropOn(...graveyard());
    expect(onAction).not.toHaveBeenCalled();
    expect(el("attack-reason")).toHaveTextContent(REASON);
  });

  it("R8750000 a graveyard lit for a playable card shows no Disenchant mark", () => {
    const view = aimedView({ graveyard: true });
    render(<Game view={view} legal={[{ type: "play", instanceId: "g1" }]} onAction={vi.fn()} />);
    expect(el(DISENCHANT_DROP_TESTID)).toHaveAttribute("data-glow", "ready");
    expect(mark()).toBeNull();
  });

  it("R8750000 a card clicked first and then dragged draws the arrow and is Disenchanted", () => {
    const onAction = vi.fn();
    render(<Game view={aimedView()} legal={[aim("e1"), aim("e2"), DISENCHANT_T1]} onAction={onAction} />);

    fireEvent.click(el("hand-card-t1"));
    expect(el("hand-card-t1")).toHaveAttribute("data-selected", "true");
    lift(el("hand-card-t1"));
    expect(screen.getByTestId("drag-arrow")).toBeTruthy();
    dropOn(...onMark());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);
  });

  it("R8750000 a targeted card with no legal target or too little mana (no play listed) is still lifted and Disenchanted", () => {
    const onAction = vi.fn();
    render(<Game view={aimedView({ playReason: "Not enough mana" })} legal={[DISENCHANT_T1]} onAction={onAction} />);

    lift(el("hand-card-t1"));
    // No play, so no target to aim at: the card follows the pointer as a ghost.
    expect(screen.getByTestId("drag-ghost")).toBeTruthy();
    dropOn(...onMark());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);
  });

  it("R8750000 a Unit with a zone and then a target is Disenchanted before its zone is picked, and again from the hand after", () => {
    const zone = { row: "units", lane: 3 } as const;
    const onAction = vi.fn();
    render(<Game view={aimedView()} legal={[aim("e1", { zone }), aim("e2", { zone }), DISENCHANT_T1]} onAction={onAction} />);

    lift(el("hand-card-t1"));
    expect(screen.getByTestId("drag-ghost")).toBeTruthy();
    dropOn(...onMark());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);

    onAction.mockClear();
    lift(el("hand-card-t1"));
    dropOn(el("zone-you-units-3"));
    // The zone is picked and its target is not: lifted from the zone, the play aims and offers no Disenchant.
    lift(el("zone-you-units-3"));
    expect(screen.getByTestId("drag-arrow")).toBeTruthy();
    expect(mark()).toBeNull();
    dropOn(el("board"));
    expect(onAction).not.toHaveBeenCalled();
    // The hand card, pressed again, lifts afresh with it.
    lift(el("hand-card-t1"));
    dropOn(...onMark());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);
  });

  it("R8750000 a press begun inside the drop area takes no drop there until the pointer has left it", () => {
    const onAction = vi.fn();
    render(<Game view={aimedView()} legal={[DISENCHANT_T1]} onAction={onAction} />);
    /** The area over the hand's strip: it holds the press (200, 400) and the short drag above it. */
    const coverThePress = (): void => {
      const area = mark();
      if (area === null) throw new Error("no drop area");
      area.getBoundingClientRect = () => ({ left: 180, right: 260, top: 370, bottom: 420, width: 80, height: 50, x: 180, y: 370, toJSON: () => ({}) });
    };
    const moveTo = (stack: Element[], y: number): void => {
      under = stack;
      fireEvent.pointerMove(window, { pointerId: POINTER, clientX: START.x, clientY: y });
    };
    const releaseAt = (y: number): void => {
      fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: START.x, clientY: y });
    };

    lift(el("hand-card-t1"));
    coverThePress();
    moveTo(onMark(), 380);
    expect(screen.getByTestId("drag-ghost")).toHaveAttribute("data-valid", "false");
    releaseAt(380);
    expect(onAction).not.toHaveBeenCalled();

    lift(el("hand-card-t1"));
    coverThePress();
    moveTo([el("board")], 200);
    moveTo(onMark(), 380);
    expect(screen.getByTestId("drag-ghost")).toHaveAttribute("data-valid", "true");
    releaseAt(380);
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);
  });
});

describe("R8750002 a click does not cast a card that may also be Disenchanted", () => {
  it.each([true, false])("R8750002 a click on a card with one aimed play and a disenchant sends nothing; a click on the target casts it (drag to play: %s)", (dragToPlay) => {
    writeSettings({ dragToPlay });
    const onAction = vi.fn();
    render(<Game view={aimedView()} legal={[aim("e1"), DISENCHANT_T1]} onAction={onAction} />);

    fireEvent.click(el("hand-card-t1"));
    expect(onAction).not.toHaveBeenCalled();
    expect(el("hand-card-t1")).toHaveAttribute("data-selected", "true");
    expect(el("card-e1")).toHaveAttribute("data-glow", "ready");

    fireEvent.click(el("card-e1"));
    expect(onAction.mock.calls).toEqual([[aim("e1")]]);
  });

  it("R8750002 the card it selected is still Disenchanted or played by a drag, and a second click puts it down", () => {
    const onAction = vi.fn();
    render(<Game view={aimedView()} legal={[aim("e1"), DISENCHANT_T1]} onAction={onAction} />);

    fireEvent.click(el("hand-card-t1"));
    fireEvent.click(el("hand-card-t1"));
    expect(el("hand-card-t1")).not.toHaveAttribute("data-selected", "true");

    fireEvent.click(el("hand-card-t1"));
    lift(el("hand-card-t1"));
    dropOn(...onMark());
    expect(onAction.mock.calls).toEqual([[DISENCHANT_T1]]);

    onAction.mockClear();
    fireEvent.click(el("hand-card-t1"));
    lift(el("hand-card-t1"));
    dropOn(el("card-e1"));
    expect(onAction.mock.calls).toEqual([[aim("e1")]]);
  });

  it("R8750002 a click still casts an aimed card with no other move, and one whose target has no place to click", () => {
    const onAction = vi.fn();
    const { rerender } = render(<Game view={aimedView()} legal={[aim("e1")]} onAction={onAction} />);
    fireEvent.click(el("hand-card-t1"));
    expect(onAction.mock.calls).toEqual([[aim("e1")]]);

    onAction.mockClear();
    rerender(<Game view={aimedView({ graveyard: true })} legal={[aim("g1"), DISENCHANT_T1]} onAction={onAction} />);
    fireEvent.click(el("hand-card-t1"));
    expect(onAction.mock.calls).toEqual([[aim("g1")]]);
  });
});
