// R10185000: the reveal of your own draw (DrawReveal.tsx), through `Game` and on its own.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, CardView, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests } from "../fx/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, withEvents } from "../test/fixtures.ts";
import { ANIMATIONS, createAnimationQueue } from "./animations.ts";
import { DRAW_REVEAL_HOLD_MS, DRAW_REVEAL_HOME_MS, DRAW_REVEAL_OUT_MS } from "./config.ts";
import DrawReveal, { DRAW_REVEAL_SLOT_ATTRIBUTE, DRAW_REVEAL_TESTID } from "./DrawReveal.tsx";
import Game from "./Game.tsx";

const CARD = "core-055";
const NAME = CATALOG[CARD]?.name ?? "";
const REVEAL_MS = DRAW_REVEAL_OUT_MS + DRAW_REVEAL_HOLD_MS + DRAW_REVEAL_HOME_MS;
const DRAWN_MS = ANIMATIONS.drawn.durationMs;
const TURN: GameEvent = { type: "turnStarted", player: "p1", turn: 2 };
const END: ActionBody = { type: "endTurn" };

const drawn = (instanceId: string, player: "p1" | "p2" = "p1"): GameEvent => ({ type: "drawn", player, instanceId, defId: CARD });

const view = (ids: readonly string[], over: Partial<PlayerView> = {}): PlayerView =>
  baseView({
    you: emptySide("p1", { hand: ids.map((instanceId): CardView => card({ instanceId, defId: CARD })), libraryCount: 12 }),
    opponent: emptySide("p2", { hand: { count: 4 } }),
    ...over,
  });

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

type Mount = { onAction: ReturnType<typeof vi.fn>; rerender: (next: PlayerView, legal?: readonly ActionBody[]) => void };

/** A board on `before`, then shown `ids` in hand after `events`. */
function draw(events: GameEvent[], ids: readonly string[], options: { legal?: readonly ActionBody[]; before?: PlayerView } = {}): Mount {
  const onAction = vi.fn();
  const first = withEvents(options.before ?? view([]), [TURN]);
  const tree = (next: PlayerView, legal: readonly ActionBody[]) => withCatalog(<Game view={next} legal={legal} onAction={onAction} />);
  const { rerender } = render(tree(first, []));
  const next = (value: PlayerView, legal: readonly ActionBody[] = options.legal ?? []) => rerender(tree(value, legal));
  next(withEvents(view(ids), [TURN, ...events]));
  return { onAction, rerender: next };
}

const reveals = (): HTMLElement[] => screen.queryAllByTestId(DRAW_REVEAL_TESTID);
const hidden = (): Element[] => Array.from(document.querySelectorAll(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`));
const slotOf = (id: string): Element | null => screen.getByTestId(`hand-card-${id}`).closest(".hand-slot");

beforeEach(() => {
  vi.useFakeTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
  window.localStorage.clear();
});

describe("R10185000 a drawn card is shown large on its way to the hand", () => {
  it("R10185000 one drawn card shows its face, then lands and shows its slot", () => {
    draw([drawn("c50")], ["c50"]);
    const [reveal] = reveals();
    expect(reveal).toHaveAttribute("data-instance", "c50");
    expect(reveal).toHaveAttribute("data-phase", "out");
    expect(reveal).toHaveAttribute("aria-hidden", "true");
    expect(reveal).toHaveTextContent(NAME);
    expect(reveal?.style.pointerEvents).toBe("none");
    expect(reveal).not.toHaveAttribute("data-animating");
    expect(reveal).not.toHaveAttribute("data-showcase");
    expect(screen.queryByTestId("hand-card-c50"), "the board holds the old view while the entry plays").toBeNull();

    advance(DRAWN_MS);
    expect(slotOf("c50")).toHaveAttribute(DRAW_REVEAL_SLOT_ATTRIBUTE, "hidden");
    expect(screen.queryByTestId("animation-queue"), "the queue has settled").toBeNull();
    expect(reveals()).toHaveLength(1);

    advance(DRAW_REVEAL_OUT_MS + DRAW_REVEAL_HOLD_MS - DRAWN_MS);
    expect(reveals()[0]).toHaveAttribute("data-phase", "home");
    expect(slotOf("c50")).toHaveAttribute(DRAW_REVEAL_SLOT_ATTRIBUTE);
    advance(DRAW_REVEAL_HOME_MS - 1);
    expect(reveals()).toHaveLength(1);
    advance(1);
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });

  it("R10185000 three draws overlap, and the last ends one reveal after its own start", () => {
    draw([drawn("c50"), drawn("c51"), drawn("c52")], ["c50", "c51", "c52"]);
    expect(reveals()).toHaveLength(1);
    advance(DRAWN_MS);
    expect(reveals()).toHaveLength(2);
    advance(DRAWN_MS);
    expect(reveals().map((reveal) => reveal.getAttribute("data-instance"))).toEqual(["c50", "c51", "c52"]);
    expect(reveals().map((reveal) => reveal.style.getPropertyValue("--draw-place"))).toEqual(["0", "1", "2"]);
    advance(REVEAL_MS - 2 * DRAWN_MS);
    expect(reveals().map((reveal) => reveal.getAttribute("data-instance")), "the first has landed").toEqual(["c51", "c52"]);
    advance(2 * DRAWN_MS - 1);
    expect(reveals().map((reveal) => reveal.getAttribute("data-instance"))).toEqual(["c52"]);
    advance(1);
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });

  it("R10185000 End turn and the drawn card are live as soon as the queue settles, with the reveal still up", () => {
    const play: ActionBody = { type: "play", instanceId: "c50" };
    const { onAction } = draw([drawn("c50")], ["c50"], { legal: [END, play] });
    advance(DRAWN_MS);
    expect(reveals()).toHaveLength(1);
    expect(screen.getByTestId("end-turn")).toBeEnabled();
    expect(screen.getByTestId("hand-card-c50")).toHaveAttribute("data-legal", "true");
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(onAction).toHaveBeenCalledWith(END);
  });

  it("R10185000 a press ends the reveal and still reaches its target", () => {
    const { onAction } = draw([drawn("c50")], ["c50"], { legal: [END] });
    advance(DRAWN_MS);
    fireEvent.pointerDown(screen.getByTestId("end-turn"));
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(onAction).toHaveBeenCalledWith(END);
  });

  it("R10185000 the focus, and the pointer, on the unseen slot end the reveal too", () => {
    draw([drawn("c50")], ["c50"], { legal: [{ type: "play", instanceId: "c50" }] });
    advance(DRAWN_MS);
    fireEvent.focusIn(screen.getByTestId("end-turn"));
    expect(reveals(), "focus elsewhere leaves it").toHaveLength(1);
    fireEvent.focusIn(screen.getByTestId("hand-card-c50"));
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
    cleanup();
    draw([drawn("c51")], ["c51"]);
    advance(DRAWN_MS);
    fireEvent.pointerOver(screen.getByTestId("hand-card-c51"));
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });

  it("R10185000 a card that lands before the view swaps waits, and no slot stays hidden", () => {
    const later: GameEvent[] = [
      { type: "turnStarted", player: "p1", turn: 3 },
      { type: "turnStarted", player: "p1", turn: 4 },
    ];
    draw([drawn("c50"), ...later], ["c50"]);
    advance(REVEAL_MS);
    expect(screen.queryByTestId("hand-card-c50"), "the board still shows the old view").toBeNull();
    expect(reveals()).toHaveLength(1);
    expect(reveals()[0]).toHaveAttribute("data-phase", "landed");
    advance(10_000);
    expect(screen.getByTestId("hand-card-c50")).toBeInTheDocument();
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });

  it("R10185000 a full hand shows the burn notice and no reveal", () => {
    draw(
      [
        drawn("c90"),
        { type: "burned", instanceId: "c90", defId: CARD, owner: "p1" },
        { type: "enteredGraveyard", instanceId: "c90", defId: CARD, owner: "p1" },
      ],
      [],
    );
    expect(reveals()).toHaveLength(0);
    advance(DRAWN_MS);
    expect(screen.getByTestId("burn-notice-you")).toBeInTheDocument();
    expect(reveals()).toHaveLength(0);
  });

  it("R10185000 the opponent's draw puts no face or card id in the DOM", () => {
    draw([{ type: "drawn", player: "p2", instanceId: "hidden", defId: "hidden" }, drawn("c77", "p2")], []);
    advance(10_000);
    expect(reveals()).toHaveLength(0);
    expect(document.body.innerHTML).not.toContain("c77");
    expect(document.body.innerHTML).not.toContain(CARD);
  });

  it("R10185000 reduced motion shows the card in the hand at once", () => {
    writeSettings({ reduceMotion: true });
    draw([drawn("c50")], ["c50"]);
    expect(screen.getByTestId("hand-card-c50")).toBeInTheDocument();
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });

  it("R10185000 a silent board shows no reveal", () => {
    const first = withEvents(view([]), [TURN]);
    const tree = (next: PlayerView) => withCatalog(<Game view={next} legal={[]} onAction={vi.fn()} silent />);
    const { rerender } = render(tree(first));
    rerender(tree(withEvents(view(["c50"]), [TURN, drawn("c50")])));
    expect(reveals()).toHaveLength(0);
  });

  it("R10185000 the card leaving the hand, and a result, take the reveal with them", () => {
    const events = [drawn("c50")];
    const first = draw(events, ["c50"]);
    expect(reveals()).toHaveLength(1);
    first.rerender(withEvents(view([]), [TURN, ...events]));
    expect(reveals()).toHaveLength(0);
    cleanup();
    const second = draw(events, ["c50"]);
    second.rerender(withEvents(view(["c50"], { result: { winner: "p1", reason: "concede" } as PlayerView["result"] }), [TURN, ...events]));
    advance(DRAWN_MS);
    expect(reveals()).toHaveLength(0);
    expect(hidden()).toHaveLength(0);
  });
});

/** The layer on its own, over a hand slot: its queue is the test's, so nothing else ends it. */
function alone(start: PlayerView) {
  const timers: (() => void)[] = [];
  const queue = createAnimationQueue({ schedule: (fn) => timers.push(fn), reducedMotion: false, drawRevealIn: () => start });
  const host = document.createElement("div");
  host.innerHTML = '<div class="hand-slot"><span data-testid="hand-card-c50"></span></div>';
  document.body.appendChild(host);
  const tree = (next: PlayerView) => withCatalog(<DrawReveal view={next} shown={next} queue={queue} host={host} />);
  const utils = render(tree(start));
  act(() => queue.enqueue([drawn("c50")], view([])));
  return { queue, host, rerender: (next: PlayerView) => utils.rerender(tree(next)), unmount: utils.unmount };
}

describe("R10185000 the layer leaves nothing behind", () => {
  it("R10185000 a hotseat hand-over leaves no reveal in the same commit", () => {
    const { host, rerender } = alone(view(["c50"]));
    expect(reveals()).toHaveLength(1);
    expect(host.querySelector(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`)).not.toBeNull();
    // The other seat's view, which keeps a card under the same id: filtered in the render itself.
    rerender(view(["c50"], { viewer: "p2" }));
    expect(reveals()).toHaveLength(0);
    expect(host.querySelector(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`)).toBeNull();
    host.remove();
  });

  it("R10185000 a drain and an unmount leave nothing behind", () => {
    const first = alone(view(["c50"]));
    expect(reveals()).toHaveLength(1);
    act(() => first.queue.drain());
    expect(reveals()).toHaveLength(0);
    expect(first.host.querySelector(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`)).toBeNull();
    first.unmount();
    first.host.remove();

    const second = alone(view(["c50"]));
    expect(second.host.querySelector(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`)).not.toBeNull();
    second.unmount();
    expect(second.host.querySelector(`[${DRAW_REVEAL_SLOT_ATTRIBUTE}]`)).toBeNull();
    expect(reveals()).toHaveLength(0);
    advance(10_000);
    second.host.remove();
  });
});
