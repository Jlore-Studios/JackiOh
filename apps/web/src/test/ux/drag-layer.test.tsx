// Polish task 7, B36 to B39 and B42 (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md, Surface S9 and S10): pointer-driven drag through `<Game/>`. jsdom's
// `elementsFromPoint` is stubbed; presses target elements and moves/releases target `window`. S9 must not
// need `isPrimary` or `pointerType`; expected bodies from `legal` are compared with click-click.

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { getAudioEngine } from "../../audio/engine.ts";
import { resetFxSettingsForTests, setFxSettings } from "../../fx/settings.ts";
import Game from "../../game/Game.tsx";
import { dropPointOfTestid } from "../../game/drag/landing.ts";
import { DRAG_THRESHOLD_PX } from "../../game/drag/model.ts";
import { DRAG_RETURN_MS, DRAG_TILT_MAX_DEG, DRAG_TILT_SETTLE_MS } from "../../game/drag/tilt.ts";
import { HAPTIC_PATTERNS, resetSharedHapticsForTests } from "../../haptics/haptics.ts";
import { resetHapticsSettingsForTests, writeHapticsSettings } from "../../haptics/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/index.ts";
import { baseView, card, emptySide, pendingFor, unit, withEvents } from "../fixtures.ts";

/** h1 plays in lanes 3 or 4; s1 has one candidate; n1 has no play; u1 attacks e1 or the hero; u2 only switches. */
function dragView(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "h1", defId: "core-008", cost: 3 }),
        card({ instanceId: "s1", defId: "core-005", cost: 1 }),
        card({ instanceId: "n1", defId: "core-019", cost: 2 }),
      ],
      units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2" }), null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
    }),
  });
}

const H1_LANE3: ActionBody = { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } };
const H1_LANE4: ActionBody = { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } };
const S1_PLAY: ActionBody = { type: "play", instanceId: "s1" };
const U1_E1: ActionBody = { type: "attack", attackerId: "u1", targetId: "e1" };
const U1_HERO: ActionBody = { type: "attack", attackerId: "u1", targetId: "hero-p2" };

const LEGAL: readonly ActionBody[] = [
  H1_LANE3,
  H1_LANE4,
  S1_PLAY,
  U1_E1,
  U1_HERO,
  { type: "switchPosition", instanceId: "u2" },
  { type: "endTurn" },
  { type: "offerDraw" },
  { type: "concede" },
];

function renderGame(onAction = vi.fn()) {
  const utils = render(<Game view={dragView()} legal={LEGAL} onAction={onAction} />);
  return { ...utils, onAction };
}

const el = (testid: string): HTMLElement => screen.getByTestId(testid);

const POINTER = 1;
const START = { x: 200, y: 400 };

let under: Element[] = [];

function over(...stack: Element[]): void {
  under = stack;
}

function press(target: Element, options: { button?: number; pointerId?: number; pointerType?: "touch" | "mouse" } = {}): void {
  fireEvent.pointerDown(target, {
    pointerType: options.pointerType,
    pointerId: options.pointerId ?? POINTER,
    button: options.button ?? 0,
    clientX: START.x,
    clientY: START.y,
  });
}

function move(x: number, y: number, pointerId = POINTER): void {
  fireEvent.pointerMove(window, { pointerId, clientX: x, clientY: y });
}

function release(x = START.x, y = START.y): void {
  fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: x, clientY: y });
}

/** `fireEvent.contextMenu` sends no pointer type; a browser's `contextmenu` is a `PointerEvent` that has one. */
function contextMenu(target: Element, pointerType: "touch" | "mouse"): boolean {
  return fireEvent(target, new window.PointerEvent("contextmenu", { bubbles: true, cancelable: true, pointerType }));
}

function tap(target: Element): void {
  press(target, { pointerType: "touch" });
  fireEvent.pointerUp(target, { pointerId: POINTER, pointerType: "touch", button: 0, clientX: START.x, clientY: START.y });
  fireEvent.click(target);
}

function lift(source: Element): void {
  over(source);
  press(source);
  move(START.x, START.y - 20);
}

function expectNoDrag(): void {
  expect(screen.queryByTestId("drag-layer")).toBeNull();
  expect(screen.queryByTestId("drag-ghost")).toBeNull();
  expect(screen.queryByTestId("drag-arrow")).toBeNull();
  expect(screen.queryByTestId("drag-reticle")).toBeNull();
  expect(document.documentElement).not.toHaveAttribute("data-dragging");
}

function expectBoardIdle(): void {
  expect(el("hand-card-h1")).not.toHaveAttribute("data-selected");
  expect(el("card-u1")).not.toHaveAttribute("data-selected");
  for (const zone of ["zone-you-units-3", "zone-you-units-4"]) {
    expect(el(zone)).not.toHaveAttribute("data-glow");
    expect(el(zone)).toHaveAttribute("data-legal", "false");
  }
  expect(el("hero-opponent")).not.toHaveAttribute("data-glow");
  expect(screen.queryByTestId("prompt-modal")).toBeNull();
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

describe("B36 dragging a hand card onto a glowing zone plays it", () => {
  it("B36 a press on a legal hand card and an 8 px move lift it: its zones glow, the ghost shows, <html data-dragging=play>", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");

    over(source);
    press(source);
    move(START.x, START.y - DRAG_THRESHOLD_PX);

    expect(el("zone-you-units-3")).toHaveAttribute("data-glow", "ready");
    expect(el("zone-you-units-4")).toHaveAttribute("data-glow", "ready");
    expect(el("zone-you-units-5")).not.toHaveAttribute("data-glow");

    expect(el("drag-layer")).toHaveAttribute("data-kind", "play");
    expect(el("drag-ghost")).toHaveAttribute("data-instance-id", "h1");
    expect(screen.queryByTestId("drag-arrow")).toBeNull();
    expect(document.documentElement).toHaveAttribute("data-dragging", "play");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B36 the ghost shows the card's name and cost, and nothing in the overlay carries a card testid", () => {
    renderGame();
    lift(el("hand-card-h1"));

    // The fixture has no catalog in context; the engine's own names the card.
    expect(el("drag-ghost")).toHaveTextContent("Mr. Vanilla");
    expect(el("drag-ghost")).toHaveTextContent("3");
    const layer = el("drag-layer");
    expect(within(layer).queryAllByTestId(/^(hand-)?card-/)).toHaveLength(0);
  });

  it("B36 hovering a glowing zone puts the reticle on it", () => {
    renderGame();
    lift(el("hand-card-h1"));

    over(el("zone-you-units-4"));
    move(420, 180);

    expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
  });

  it("B36 releasing over a glowing zone sends the same play click-click sends", () => {
    const clicks = renderGame();
    fireEvent.click(el("hand-card-h1"));
    fireEvent.click(el("zone-you-units-4"));
    expect(clicks.onAction).toHaveBeenCalledTimes(1);
    const clickClick = clicks.onAction.mock.calls[0]?.[0] as ActionBody;
    clicks.unmount();

    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    over(el("zone-you-units-4"));
    move(420, 180);
    release(420, 180);

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(clickClick);
    expect(onAction).toHaveBeenCalledWith(H1_LANE4);
    expectNoDrag();
  });

  it("B36 a one-candidate spell sends nothing while lifted, and is played when released over the board", () => {
    const { onAction } = renderGame();
    lift(el("hand-card-s1"));

    expect(el("drag-layer")).toHaveAttribute("data-kind", "play");
    expect(onAction).not.toHaveBeenCalled();

    over(el("board"));
    move(420, 180);
    release(420, 180);

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(S1_PLAY);
    expectNoDrag();
  });

  it("B36 a press with a button other than the primary one starts no drag", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");

    over(source);
    press(source, { button: 2 });
    move(START.x, START.y - 40);

    expectNoDrag();
    expect(el("zone-you-units-4")).not.toHaveAttribute("data-glow");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B36 a move by a different pointer does not start the press's drag", () => {
    renderGame();
    const source = el("hand-card-h1");

    over(source);
    press(source);
    move(START.x, START.y - 40, POINTER + 1);

    expectNoDrag();
  });
});

describe("B37 dragging an attacker shows the arrow and attacks where it is released", () => {
  it("B37 an attacker lifted past the threshold shows the arrow from its card and no ghost", () => {
    const { onAction } = renderGame();
    lift(el("card-u1"));

    expect(el("drag-layer")).toHaveAttribute("data-kind", "attack");
    expect(el("drag-arrow")).toHaveAttribute("data-from", "card-u1");
    // Four copies of one shaft, each shown for a quarter of the loop (drag.css).
    const pulses = [...el("drag-arrow").querySelectorAll(".drag-arrow-pulse")];
    expect(pulses.map((pulse) => pulse.getAttribute("data-phase"))).toEqual(["0", "1", "2", "3"]);
    expect(new Set(pulses.map((pulse) => pulse.getAttribute("d"))).size).toBe(1);
    expect(screen.queryByTestId("drag-ghost")).toBeNull();
    expect(document.documentElement).toHaveAttribute("data-dragging", "attack");
    expect(el("hero-opponent")).toHaveAttribute("data-glow", "ready");
    expect(el("card-e1")).toHaveAttribute("data-glow", "ready");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B37 hovering the glowing enemy hero shows the reticle on it and marks the arrow valid", () => {
    renderGame();
    lift(el("card-u1"));

    // A child hit resolves to the nearest testid.
    const hero = el("hero-opponent");
    over(hero.firstElementChild ?? hero, hero);
    move(600, 60);

    expect(el("drag-reticle")).toHaveAttribute("data-target", "hero-opponent");
    expect(el("drag-arrow")).toHaveAttribute("data-valid", "true");
  });

  it("B37 releasing on the enemy hero sends the same attack click-click sends", () => {
    const clicks = renderGame();
    fireEvent.click(el("card-u1"));
    fireEvent.click(el("hero-opponent"));
    expect(clicks.onAction).toHaveBeenCalledTimes(1);
    const clickClick = clicks.onAction.mock.calls[0]?.[0] as ActionBody;
    clicks.unmount();

    const { onAction } = renderGame();
    lift(el("card-u1"));
    over(el("hero-opponent"));
    move(600, 60);
    release(600, 60);

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(clickClick);
    expect(onAction).toHaveBeenCalledWith(U1_HERO);
    expectNoDrag();
  });

  it("#6128 an attacker's drag hit-tests once per pointer event, and the release reads its own point", () => {
    const { onAction } = renderGame();
    lift(el("card-u1"));
    const points: string[] = [];
    document.elementsFromPoint = ((x: number, y: number) => {
      points.push(`${x},${y}`);
      return under;
    }) as Document["elementsFromPoint"];

    over(el("hero-you"));
    move(600, 700);
    expect(points).toEqual(["600,700"]);
    over(el("hero-opponent"));
    move(600, 60);
    expect(points).toEqual(["600,700", "600,60"]);
    expect(el("drag-reticle")).toHaveAttribute("data-target", "hero-opponent");

    // A release reads its drop and its refused zone off one hit test, at its own point.
    over(el("hero-you"));
    release(610, 710);
    expect(points).toEqual(["600,700", "600,60", "610,710"]);
    expect(onAction).not.toHaveBeenCalled();
    expectNoDrag();
  });

  it("B37 hovering something that is not a target shows no reticle and an invalid arrow", () => {
    renderGame();
    lift(el("card-u1"));

    over(el("hero-you"));
    move(600, 700);
    expect(screen.queryByTestId("drag-reticle")).toBeNull();
    expect(el("drag-arrow")).toHaveAttribute("data-valid", "false");

    over(el("zone-you-units-4"));
    move(420, 500);
    expect(screen.queryByTestId("drag-reticle")).toBeNull();
    expect(el("drag-arrow")).toHaveAttribute("data-valid", "false");
  });

  it("B37 an enemy unit is not a drag source", () => {
    renderGame();
    lift(el("card-e1"));

    expectNoDrag();
  });
});

describe("B38 a canceled drag goes back to idle, sends nothing, and swallows the click after the release", () => {
  const CANCELS: [string, () => void][] = [
    ["Escape", () => fireEvent.keyDown(window, { key: "Escape" })],
    ["contextmenu", () => fireEvent.contextMenu(el("board"))],
    ["pointercancel", () => fireEvent.pointerCancel(window, { pointerId: POINTER })],
  ];

  it.each(CANCELS)("B38 %s during a card drag cancels it", (_name, cancel) => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");
    lift(source);
    expect(el("drag-layer")).toBeInTheDocument();

    cancel();

    expectNoDrag();
    expectBoardIdle();
    expect(onAction).not.toHaveBeenCalled();

    release();
    fireEvent.click(source);

    expect(source).not.toHaveAttribute("data-selected");
    expect(el("zone-you-units-4")).toHaveAttribute("data-legal", "false");
    expect(onAction).not.toHaveBeenCalled();
  });

  it.each(CANCELS)("B38 %s during an attacker drag cancels it", (_name, cancel) => {
    const { onAction } = renderGame();
    const source = el("card-u1");
    lift(source);
    expect(el("drag-arrow")).toBeInTheDocument();

    cancel();

    expectNoDrag();
    expectBoardIdle();

    release();
    fireEvent.click(source);

    expect(source).not.toHaveAttribute("data-selected");
    expect(onAction).not.toHaveBeenCalled();
  });

  it.each(CANCELS)("B38 after %s, releasing over what was a glowing zone still sends nothing", (_name, cancel) => {
    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    over(el("zone-you-units-4"));
    move(420, 180);
    expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");

    cancel();
    release(420, 180);

    expect(onAction).not.toHaveBeenCalled();
    expectNoDrag();
    expectBoardIdle();
  });

  it("B38 contextmenu during a drag also keeps the browser's menu away", () => {
    renderGame();
    lift(el("hand-card-h1"));

    const notPrevented = fireEvent.contextMenu(el("board"));

    expect(notPrevented).toBe(false);
  });

  it("B38 releasing a card with two open zones over the board, on no drop target, cancels", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");
    lift(source);

    over(el("board"));
    move(420, 180);
    release(420, 180);

    expectNoDrag();
    expectBoardIdle();
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(source);
    expect(source).not.toHaveAttribute("data-selected");
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B38 releasing over a zone that does not glow cancels", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");
    lift(source);

    over(el("zone-you-units-5"));
    move(500, 300);
    release(500, 300);

    expectNoDrag();
    expectBoardIdle();
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(source);
    expect(source).not.toHaveAttribute("data-selected");
  });

  it("B38 releasing back over your own hand cancels, even a spell that may drop anywhere on the board", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-s1");
    lift(source);

    over(el("hand-card-n1"), el("hand-you"));
    move(260, 400);
    release(260, 400);

    expectNoDrag();
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(source);
    expect(onAction).not.toHaveBeenCalled();
    expect(source).not.toHaveAttribute("data-selected");
  });

  it("B38 releasing an attacker on a unit that is not its target cancels", () => {
    const { onAction } = renderGame();
    const source = el("card-u1");
    lift(source);

    over(el("card-u2"));
    move(300, 500);
    release(300, 500);

    expectNoDrag();
    expectBoardIdle();
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(source);
    expect(source).not.toHaveAttribute("data-selected");
  });
});

describe("B39 a short press is a click, and click-click works with drag to play on or off", () => {
  it("B39 a press that moves 7 px starts no drag, and click-click then plays the card", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");

    over(source);
    press(source);
    move(START.x, START.y - (DRAG_THRESHOLD_PX - 1));
    expectNoDrag();
    release(START.x, START.y - (DRAG_THRESHOLD_PX - 1));
    fireEvent.click(source);

    expect(source).toHaveAttribute("data-selected", "true");
    fireEvent.click(el("zone-you-units-3"));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(H1_LANE3);
    expectNoDrag();
  });

  it("B39 a press on an attacker with no move lets click-click attack", () => {
    const { onAction } = renderGame();
    const source = el("card-u1");

    over(source);
    press(source);
    release();
    fireEvent.click(source);
    fireEvent.click(el("card-e1"));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(U1_E1);
  });

  it("B39 with drag to play off, a long move starts no drag and a release over a zone sends nothing", () => {
    writeSettings({ dragToPlay: false });
    const { onAction } = renderGame();
    const source = el("hand-card-h1");

    over(source);
    press(source);
    move(START.x, START.y - 60);

    expectNoDrag();
    expect(el("zone-you-units-4")).not.toHaveAttribute("data-glow");

    over(el("zone-you-units-4"));
    move(420, 180);
    release(420, 180);

    expectNoDrag();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B39 with drag to play off, click-click still plays a card and attacks", () => {
    writeSettings({ dragToPlay: false });
    const { onAction } = renderGame();

    fireEvent.click(el("hand-card-h1"));
    fireEvent.click(el("zone-you-units-3"));
    fireEvent.click(el("card-u1"));
    fireEvent.click(el("hero-opponent"));

    expect(onAction).toHaveBeenCalledTimes(2);
    expect(onAction).toHaveBeenNthCalledWith(1, H1_LANE3);
    expect(onAction).toHaveBeenNthCalledWith(2, U1_HERO);
  });

  it("B39 a press on a card no play names starts no drag, however far it moves", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-n1");

    over(source);
    press(source);
    move(START.x, START.y - 60);

    expectNoDrag();
    release();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("B39 Escape cancels a click-selected play", () => {
    renderGame();
    fireEvent.click(el("hand-card-h1"));
    expect(el("hand-card-h1")).toHaveAttribute("data-selected", "true");
    expect(el("zone-you-units-4")).toHaveAttribute("data-legal", "true");

    fireEvent.keyDown(window, { key: "Escape" });

    expectBoardIdle();
  });

  it("B39 contextmenu cancels a click-selected attack and keeps the browser's menu away", () => {
    renderGame();
    fireEvent.click(el("card-u1"));
    expect(el("card-u1")).toHaveAttribute("data-selected", "true");

    const notPrevented = fireEvent.contextMenu(el("board"));

    expect(notPrevented).toBe(false);
    expectBoardIdle();
  });

  it("B39 contextmenu with nothing selected is left to the browser", () => {
    renderGame();

    const notPrevented = fireEvent.contextMenu(el("board"));

    expect(notPrevented).toBe(true);
    expectBoardIdle();
  });

  it("R2617000 a touch contextmenu on a card keeps a selected attacker and its targets, and tapping one attacks", () => {
    const { onAction } = renderGame();
    fireEvent.click(el("card-u1"));

    const notPrevented = contextMenu(el("card-e1"), "touch");

    expect(notPrevented).toBe(false);
    expect(el("card-u1")).toHaveAttribute("data-selected", "true");
    expect(el("hero-opponent")).toHaveAttribute("data-glow");

    tap(el("card-e1"));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(U1_E1);
  });

  it("R2617000 a touch contextmenu keeps a selected card and its zones, and tapping one plays it", () => {
    const { onAction } = renderGame();
    fireEvent.click(el("hand-card-h1"));

    const notPrevented = contextMenu(el("card-e1"), "touch");

    expect(notPrevented).toBe(false);
    expect(el("hand-card-h1")).toHaveAttribute("data-selected", "true");
    expect(el("zone-you-units-3")).toHaveAttribute("data-legal", "true");

    tap(el("zone-you-units-3"));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(H1_LANE3);
  });

  it("R2617000 a touch contextmenu on the bare board is prevented, with or without a selection", () => {
    renderGame();

    expect(contextMenu(el("board"), "touch")).toBe(false);
    expectBoardIdle();

    fireEvent.click(el("card-u1"));

    expect(contextMenu(el("board"), "touch")).toBe(false);
    expect(el("card-u1")).toHaveAttribute("data-selected", "true");
  });

  it.each([
    ["with nothing selected", false],
    ["already selected", true],
  ])("R2617000 a touch held on a card %s and then dragged still lifts it", (_name, selected) => {
    renderGame();
    const source = el("hand-card-h1");
    if (selected) fireEvent.click(source);

    over(source);
    press(source, { pointerType: "touch" });
    contextMenu(source, "touch");
    move(START.x, START.y - 60);

    expect(el("drag-layer")).toHaveAttribute("data-kind", "play");
  });

  it.each(["hand-card-h1", "card-u1"])("B39 a mouse contextmenu cancels the click selection of %s", (testid) => {
    renderGame();
    fireEvent.click(el(testid));
    expect(el(testid)).toHaveAttribute("data-selected", "true");

    const notPrevented = contextMenu(el("board"), "mouse");

    expect(notPrevented).toBe(false);
    expectBoardIdle();
  });

  it("B38 a touch contextmenu during a drag cancels it", () => {
    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    expect(el("drag-layer")).toBeInTheDocument();

    const notPrevented = contextMenu(el("board"), "touch");

    expect(notPrevented).toBe(false);
    expectNoDrag();
    expectBoardIdle();
    release();
    expect(onAction).not.toHaveBeenCalled();
  });

  it.each(["hand-card-h1", "board"])(
    "B39 a mouse contextmenu on %s with nothing selected forgets the press, so the next move lifts no card",
    (testid) => {
      renderGame();
      const source = el("hand-card-h1");

      over(source);
      press(source, { pointerType: "mouse" });
      const notPrevented = contextMenu(el(testid), "mouse");
      move(START.x, START.y - 60);

      // A card's own handler takes the menu for its sheet; the bare board leaves it to the browser.
      if (testid === "board") expect(notPrevented).toBe(true);
      expectNoDrag();
    },
  );

  it("B39 the click swallow after a drag is disarmed by the next press, so the next click goes through", () => {
    const { onAction } = renderGame();
    const source = el("hand-card-h1");

    lift(source);
    over(el("board"));
    release(420, 180);
    expectNoDrag();

    over(source);
    press(source);
    release();
    fireEvent.click(source);

    expect(source).toHaveAttribute("data-selected", "true");
    fireEvent.click(el("zone-you-units-4"));
    expect(onAction).toHaveBeenCalledWith(H1_LANE4);
  });
});


function afterH1(): PlayerView {
  const before = dragView();
  const hand = before.you.hand as ReturnType<typeof card>[];
  const units = [...before.you.units];
  units[3] = unit("p1", { instanceId: "h1", defId: "core-008" });
  return { ...before, you: { ...before.you, hand: hand.filter((c) => c.instanceId !== "h1"), units } };
}

function slotOf(testid: string): HTMLElement {
  const slot = el(testid).closest(".hand-slot");
  if (!(slot instanceof HTMLElement)) throw new Error(`${testid} is not in a hand slot`);
  return slot;
}

function dropH1OnLane4(): void {
  lift(el("hand-card-h1"));
  over(el("zone-you-units-4"));
  move(420, 180);
  release(420, 180);
}

describe("B42 a dropped play stays where it landed until the board shows the play", () => {
  it("B42 after the drop the card is drawn on its zone and is out of the fan, with the drag itself over", () => {
    const { onAction } = renderGame();
    dropH1OnLane4();

    expect(onAction).toHaveBeenCalledWith(H1_LANE4);
    expectNoDrag();
    expect(el("drag-landing")).toBeInTheDocument();
    expect(el("drag-landing-card")).toHaveAttribute("data-instance-id", "h1");
    expect(el("drag-landing-card")).toHaveAttribute("data-landing", "true");
    expect(slotOf("hand-card-h1")).toHaveAttribute("data-landing", "true");
    expect(slotOf("hand-card-s1")).not.toHaveAttribute("data-landing");
  });

  it("B42 it goes as soon as the board shows a newer view: the card is on the field and nothing is marked", () => {
    const { onAction, rerender } = renderGame();
    dropH1OnLane4();
    expect(el("drag-landing")).toBeInTheDocument();

    rerender(<Game view={afterH1()} legal={LEGAL} onAction={onAction} />);

    expect(screen.queryByTestId("drag-landing")).toBeNull();
    expect(screen.queryByTestId("hand-card-h1")).toBeNull();
    expect(within(el("zone-you-units-4")).getByTestId("card-h1")).toBeInTheDocument();
    expect(document.querySelector('[data-landing="true"]')).toBeNull();
  });

  it("R10184000 the landed card is the same node while the next card is lifted, so its Spell's exit keeps it hidden", () => {
    renderGame();
    dropH1OnLane4();
    const landed = el("drag-landing");
    landed.setAttribute("data-fx-concealed", "now");

    lift(el("hand-card-s1"));
    expect(document.documentElement).toHaveAttribute("data-dragging");
    expect(el("drag-landing")).toBe(landed);
    move(20, 20);
    release(20, 20);
    expect(el("drag-landing")).toBe(landed);
    expect(landed).toHaveAttribute("data-fx-concealed", "now");
  });

  it("B42 a drop that sends nothing leaves nothing behind", () => {
    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    over(document.body);
    move(20, 20);
    release(20, 20);

    expect(onAction).not.toHaveBeenCalled();
    expect(screen.queryByTestId("drag-landing")).toBeNull();
    expect(slotOf("hand-card-h1")).not.toHaveAttribute("data-landing");
  });

  it("B42 an attack leaves nothing behind either: only a played card lands", () => {
    const { onAction } = renderGame();
    lift(el("card-u1"));
    over(el("hero-opponent"));
    move(420, 60);
    release(420, 60);

    expect(onAction).toHaveBeenCalledWith(U1_HERO);
    expect(screen.queryByTestId("drag-landing")).toBeNull();
  });

  it("B42 if the board never moves on (a refusal the client could not foresee), the card comes back after a while", () => {
    vi.useFakeTimers();
    try {
      renderGame();
      dropH1OnLane4();
      expect(slotOf("hand-card-h1")).toHaveAttribute("data-landing", "true");

      act(() => {
        vi.advanceTimersByTime(4_000);
      });

      expect(screen.queryByTestId("drag-landing")).toBeNull();
      expect(slotOf("hand-card-h1")).not.toHaveAttribute("data-landing");
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("#3347 a drag with weight", () => {
  let clock = 0;
  let playSfx: ReturnType<typeof vi.spyOn>;
  let vibrate: ReturnType<typeof vi.fn>;

  const sounds = (): string[] => playSfx.mock.calls.map((call: readonly unknown[]) => String(call[0]));
  const tiltOf = (): number => Number.parseFloat(el("drag-ghost").style.getPropertyValue("--drag-tilt"));
  const advance = (ms: number): void => {
    act(() => {
      vi.advanceTimersByTime(ms);
    });
  };

  beforeEach(() => {
    clock = 1000;
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    vi.spyOn(performance, "now").mockImplementation(() => clock);
    playSfx = vi.spyOn(getAudioEngine(), "playSfx").mockReturnValue(true);
    vibrate = vi.fn(() => true);
    Object.defineProperty(navigator, "vibrate", { configurable: true, value: vibrate });
    resetSharedHapticsForTests();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    Reflect.deleteProperty(navigator, "vibrate");
    resetSharedHapticsForTests();
    resetHapticsSettingsForTests();
    resetFxSettingsForTests();
  });

  it("#3347 fast moves lean the ghost the way it moves, within the cap, and it is flat DRAG_TILT_SETTLE_MS after it stops", () => {
    renderGame();
    lift(el("hand-card-h1"));
    expect(tiltOf()).toBe(0);

    clock += 10;
    move(START.x + 40, START.y - 20); // 4000 px/s: past the cap
    expect(tiltOf()).toBe(DRAG_TILT_MAX_DEG);

    clock += 10;
    move(START.x + 40 + 9, START.y - 20); // 900 px/s: half of the full speed
    expect(tiltOf()).toBeCloseTo(DRAG_TILT_MAX_DEG / 2, 1);

    clock += 10;
    move(START.x + 40 + 9 - 20, START.y - 20);
    expect(tiltOf()).toBeLessThan(0);
    expect(tiltOf()).toBeGreaterThanOrEqual(-DRAG_TILT_MAX_DEG);

    advance(DRAG_TILT_SETTLE_MS - 1);
    expect(tiltOf()).not.toBe(0);
    advance(1);
    expect(tiltOf()).toBe(0);
    expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).toBe("0deg");
  });

  it("#3347 an attacker's arrow has no ghost to lean, and a drag that ends leaves no timer behind", () => {
    renderGame();
    lift(el("card-u1"));
    clock += 10;
    move(START.x + 40, START.y - 20);
    expect(screen.queryByTestId("drag-ghost")).toBeNull();

    cleanup();
    // The effects layer's frame for a moving pointer is no timer of the drag's (jsdom 31 paces it with setTimeout).
    vi.spyOn(window, "requestAnimationFrame").mockReturnValue(0);
    renderGame();
    // R5390000: the board's effects director holds a timer of its own while mounted, so the drag's are
    // counted from what the board holds before it.
    const board = vi.getTimerCount();
    lift(el("hand-card-h1"));
    clock += 10;
    move(START.x + 40, START.y - 20);
    release();
    expect(vi.getTimerCount() - board).toBe(1); // the return's alone
    advance(DRAG_RETURN_MS);
    expect(vi.getTimerCount()).toBe(board);
  });

  it("#3347 a card let go over nothing springs back to its place in the hand, and sends nothing", () => {
    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    over();
    move(420, 180);
    release(420, 180);

    expectNoDrag();
    const home = el("drag-returning-card");
    expect(home).toHaveAttribute("data-returning", "true");
    expect(home).toHaveAttribute("data-instance-id", "h1");
    expect(home.style.getPropertyValue("--return-dx")).toBe("420px");
    expect(home.style.getPropertyValue("--return-dy")).toBe("180px");
    expect(home.style.getPropertyValue("--drag-return-ms")).toBe(`${String(DRAG_RETURN_MS)}ms`);
    expect(onAction).not.toHaveBeenCalled();

    advance(DRAG_RETURN_MS - 1);
    expect(screen.queryByTestId("drag-returning")).not.toBeNull();
    advance(1);
    expect(screen.queryByTestId("drag-returning")).toBeNull();
    expect(screen.queryByTestId("drag-returning-card")).toBeNull();
  });

  it("#3347 the spring home takes the effects speed's share of DRAG_RETURN_MS", () => {
    setFxSettings({ speed: 2 });
    renderGame();
    lift(el("hand-card-h1"));
    over();
    release(100, 100);
    expect(el("drag-returning-card").style.getPropertyValue("--drag-return-ms")).toBe(`${String(DRAG_RETURN_MS / 2)}ms`);
    advance(DRAG_RETURN_MS / 2);
    expect(screen.queryByTestId("drag-returning")).toBeNull();
  });

  it("#3347 a card played does not spring home, and the play's release point is where the stand-in starts", () => {
    const { onAction } = renderGame();
    lift(el("hand-card-h1"));
    over(el("zone-you-units-4"));
    move(420, 180);
    release(420, 180);

    expect(onAction).toHaveBeenCalledWith(H1_LANE4);
    expect(screen.queryByTestId("drag-returning")).toBeNull();
    expect(dropPointOfTestid("hand-card-h1")).toEqual({ x: 420, y: 180 });
    expect(dropPointOfTestid("hand-card-s1")).toBeNull();
  });

  it("#3347 pick-up, each tile entered, the drop and the return each sound once", () => {
    renderGame();
    lift(el("hand-card-h1"));
    expect(sounds()).toEqual(["pickUp"]);

    over(el("zone-you-units-4"));
    move(420, 180);
    move(425, 185); // still over the same tile: no new tick
    expect(sounds()).toEqual(["pickUp", "dragOver"]);

    over(el("zone-you-units-3"));
    move(300, 180);
    expect(sounds()).toEqual(["pickUp", "dragOver", "dragOver"]);

    over(); // off every tile: nothing to sound
    move(100, 100);
    expect(sounds()).toEqual(["pickUp", "dragOver", "dragOver"]);

    over(el("zone-you-units-3"));
    move(300, 180);
    release(300, 180);
    expect(sounds()).toEqual(["pickUp", "dragOver", "dragOver", "dragOver", "drop"]);
  });

  it("#3347 a card let go over nothing sounds the return once, and Escape the same", () => {
    renderGame();
    lift(el("hand-card-h1"));
    over();
    move(100, 100);
    release(100, 100);
    expect(sounds()).toEqual(["pickUp", "returnToHand"]);

    cleanup();
    playSfx.mockClear();
    renderGame();
    lift(el("hand-card-h1"));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(sounds()).toEqual(["pickUp", "returnToHand"]);
  });

  it("#3347 an attacker's drag has no card to lift or send home: none of the card sounds", () => {
    renderGame();
    lift(el("card-u1"));
    over();
    move(100, 100);
    release(100, 100);
    expect(sounds()).toEqual([]);
    expect(vibrate).not.toHaveBeenCalled();
  });

  it("#3347 lifting a card buzzes once, and not with the Vibration setting off", () => {
    renderGame();
    lift(el("hand-card-h1"));
    expect(vibrate).toHaveBeenCalledTimes(1);
    expect(vibrate).toHaveBeenCalledWith([...HAPTIC_PATTERNS.pickup]);

    cleanup();
    vibrate.mockClear();
    resetSharedHapticsForTests();
    writeHapticsSettings({ vibration: false });
    renderGame();
    lift(el("hand-card-h1"));
    expect(vibrate).not.toHaveBeenCalled();
    expect(sounds().filter((id) => id === "pickUp")).toHaveLength(2); // the sound is not the buzz's to gate
  });

  it("#3347 under reduced motion the ghost stays flat and a miss snaps home, but the sounds stay", () => {
    writeSettings({ reduceMotion: true });
    renderGame();
    lift(el("hand-card-h1"));
    clock += 10;
    move(START.x + 40, START.y - 20);
    expect(tiltOf()).toBe(0);
    over();
    release(100, 100);
    expect(screen.queryByTestId("drag-returning")).toBeNull();
    expect(sounds()).toEqual(["pickUp", "returnToHand"]);
  });

  it("#3347 with effects off the ghost stays flat and a miss snaps home, but the sounds stay", () => {
    setFxSettings({ intensity: "off" });
    renderGame();
    lift(el("hand-card-h1"));
    clock += 10;
    move(START.x + 40, START.y - 20);
    expect(tiltOf()).toBe(0);
    over();
    release(100, 100);
    expect(screen.queryByTestId("drag-returning")).toBeNull();
    expect(sounds()).toEqual(["pickUp", "returnToHand"]);
  });

  it("#3347 the tile under the ghost lifts to meet it, and lets go when the ghost leaves", () => {
    renderGame();
    lift(el("hand-card-h1"));
    expect(el("zone-you-units-4")).not.toHaveAttribute("data-drag-over");

    over(el("zone-you-units-4"));
    move(420, 180);
    expect(el("zone-you-units-4")).toHaveAttribute("data-drag-over", "true");
    expect(el("zone-you-units-3")).not.toHaveAttribute("data-drag-over");

    over(el("zone-you-units-3"));
    move(300, 180);
    expect(el("zone-you-units-4")).not.toHaveAttribute("data-drag-over");
    expect(el("zone-you-units-3")).toHaveAttribute("data-drag-over", "true");

    over();
    move(100, 100);
    expect(el("zone-you-units-3")).not.toHaveAttribute("data-drag-over");
  });

  it("#3347 an attack's arrow marks no tile, and a ended drag leaves none marked", () => {
    renderGame();
    lift(el("card-u1"));
    over(el("hero-opponent"));
    move(600, 60);
    expect(document.querySelector("[data-drag-over]")).toBeNull();

    cleanup();
    renderGame();
    lift(el("hand-card-h1"));
    over(el("zone-you-units-4"));
    move(420, 180);
    release(420, 180);
    expect(document.querySelector("[data-drag-over]")).toBeNull();
  });
});

// #3899 (`docs/implicit-states.md`, state 6): a drag held while the board's view, its burst or a prompt
// moves under it. Each burst is built as Game.test.tsx's "the board's moves wait for the board" builds one.
describe("layer states 3899", () => {
  const OPENING: GameEvent[] = [{ type: "turnStarted", player: "p1", turn: 3 }];
  /** The runner animates it, so it holds the newest view back. */
  const HIT: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };
  const ANSWER: ActionBody = { type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "A" }] };
  const asking = (): PlayerView => ({
    ...dragView(),
    pending: pendingFor("answer", [{ key: "mode:A", label: "A" }], { prompt: "Pick one" }),
  });

  function releaseOnHero(): void {
    over(el("hero-opponent"));
    move(600, 60);
    release(600, 60);
  }

  afterEach(() => {
    vi.useRealTimers();
  });

  it("a fresh view of the same turn mid-drag keeps the drag and its release attacks", () => {
    const { onAction, rerender } = renderGame();
    lift(el("card-u1"));
    rerender(<Game view={{ ...dragView(), clockMs: 59_000 }} legal={LEGAL} onAction={onAction} />);
    expect(el("drag-layer")).toHaveAttribute("data-kind", "attack");

    releaseOnHero();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(U1_HERO);
    expectNoDrag();
  });

  it("a turn that ends mid-drag sends nothing on its release and leaves the board idle", () => {
    const { onAction, rerender } = renderGame();
    lift(el("card-u1"));
    rerender(<Game view={{ ...dragView(), active: "p2", turn: dragView().turn + 1 }} legal={[]} onAction={onAction} />);

    releaseOnHero();
    expect(onAction).not.toHaveBeenCalled();
    expectNoDrag();
    expectBoardIdle();
  });

  it("a game that ends mid-drag sends nothing on its release and leaves the board idle", () => {
    const { onAction, rerender } = renderGame();
    lift(el("card-u1"));
    rerender(<Game view={{ ...dragView(), result: { winner: "p2", reason: "concede" } }} legal={[]} onAction={onAction} />);

    releaseOnHero();
    expect(onAction).not.toHaveBeenCalled();
    expectNoDrag();
    expectBoardIdle();
  });

  it("a press while a burst holds the board lifts nothing, and lifts once it catches up", () => {
    vi.useFakeTimers();
    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(dragView(), OPENING)} legal={LEGAL} onAction={onAction} />);
    rerender(<Game view={withEvents(dragView(), [...OPENING, HIT])} legal={LEGAL} onAction={onAction} />);
    expect(el("animation-queue")).toBeInTheDocument();

    lift(el("card-u1"));
    expectNoDrag();
    release();

    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    lift(el("card-u1"));
    expect(el("drag-layer")).toHaveAttribute("data-kind", "attack");
  });

  it("a hand card pressed under an open prompt lifts nothing", () => {
    const onAction = vi.fn();
    render(<Game view={asking()} legal={[ANSWER, { type: "concede" }]} onAction={onAction} />);
    expect(el("prompt-modal")).toBeInTheDocument();

    lift(el("hand-card-h1"));
    expectNoDrag();
    release();
    expect(onAction).not.toHaveBeenCalled();
  });

  // Unspecified (named for a person): while a burst holds the newest view back, `legal` is empty, so a click
  // on the hero lands on nothing; the drop reads the targets it was lifted with, and still attacks.
  it("a drag released while a burst holds the board still sends its attack, where a click then sends nothing", () => {
    vi.useFakeTimers();
    const clicks = vi.fn();
    const first = render(<Game view={withEvents(dragView(), OPENING)} legal={LEGAL} onAction={clicks} />);
    fireEvent.click(el("card-u1"));
    first.rerender(<Game view={withEvents(dragView(), [...OPENING, HIT])} legal={LEGAL} onAction={clicks} />);
    expect(el("animation-queue")).toBeInTheDocument();
    expect(el("hero-opponent")).toHaveAttribute("data-legal", "false");
    fireEvent.click(el("hero-opponent"));
    expect(clicks).not.toHaveBeenCalled();
    first.unmount();

    const onAction = vi.fn();
    const { rerender } = render(<Game view={withEvents(dragView(), OPENING)} legal={LEGAL} onAction={onAction} />);
    lift(el("card-u1"));
    rerender(<Game view={withEvents(dragView(), [...OPENING, HIT])} legal={LEGAL} onAction={onAction} />);
    expect(el("animation-queue")).toBeInTheDocument();
    releaseOnHero();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(U1_HERO);
  });

  // Unspecified (named for a person): the selection is kept across a same-turn prompt (#2924 keys on the
  // turn), so the drag does what the click does.
  it("a drag released after a prompt opened in the same turn sends its attack, as a click does then", () => {
    const clicks = vi.fn();
    const first = render(<Game view={dragView()} legal={LEGAL} onAction={clicks} />);
    fireEvent.click(el("card-u1"));
    first.rerender(<Game view={asking()} legal={[ANSWER]} onAction={clicks} />);
    expect(el("prompt-modal")).toBeInTheDocument();
    fireEvent.click(el("hero-opponent"));
    expect(clicks).toHaveBeenCalledWith(U1_HERO);
    first.unmount();

    const onAction = vi.fn();
    const { rerender } = render(<Game view={dragView()} legal={LEGAL} onAction={onAction} />);
    // With the focus on the document, jsdom fires a blur on the window as the prompt takes the focus, which
    // a browser does not, and the drag layer reads it as the tab losing the pointer: so start on the board.
    el("end-turn").focus();
    lift(el("card-u1"));
    rerender(<Game view={asking()} legal={[ANSWER]} onAction={onAction} />);
    expect(el("prompt-modal")).toBeInTheDocument();
    releaseOnHero();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(U1_HERO);
  });
});

describe("layer states 7207", () => {
  // docs/implicit-states.md G32
  // Unspecified (named for a person): R6987000 has a press on your own greyed Switch reach the board, where it
  // used to fall through to its card; a drag pressed there starts on a control, which lifts nothing.
  it("R6987000 a drag pressed on your own greyed Switch lifts nothing, idle or with an attack picked, and its release sends nothing", () => {
    const { onAction } = renderGame();
    const greyed = el("switch-u1");
    expect(greyed).toHaveAttribute("aria-disabled", "true");

    over(greyed);
    press(greyed);
    move(START.x, START.y - 20);
    expectNoDrag();
    expectBoardIdle();
    over(el("hero-opponent"));
    move(600, 60);
    release(600, 60);
    expect(onAction).not.toHaveBeenCalled();
    expectNoDrag();

    // With u1's attack picked by a click, a drag pressed on its greyed Switch lifts nothing either.
    fireEvent.click(el("card-u1"));
    expect(el("card-u1")).toHaveAttribute("data-selected", "true");
    over(greyed);
    press(greyed);
    move(START.x, START.y - 20);
    expectNoDrag();
    over(el("hero-opponent"));
    move(600, 60);
    release(600, 60);
    expect(onAction).not.toHaveBeenCalled();

    // The unit's own card still lifts its attack.
    fireEvent.keyDown(window, { key: "Escape" });
    lift(el("card-u1"));
    expect(el("drag-layer")).toHaveAttribute("data-kind", "attack");
  });
});
