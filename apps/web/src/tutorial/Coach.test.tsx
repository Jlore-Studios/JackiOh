// The coach on the board (Coach.tsx, fed by tracker.ts), on a fake lesson script and controller.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";

import { PRACTICE_IDLE_STATE, type PracticeControllerState } from "../practice/controller.ts";
import type { PracticeSnapshot } from "../practice/protocol.ts";
import { baseView, card, emptySide, resetIds } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { setReducedMotion } from "../test/setup.ts";
import { Coach } from "./Coach.tsx";
import type { LessonScript } from "./coach.ts";
import { COACH_DOCK_QUERY, COACH_PANEL_GAP_PX, COACH_SHOWCASE_WAIT_MAX_MS, COACH_TRACK_INTERVAL_MS } from "./config.ts";
import { inHand, myMain } from "./steps.ts";
import { tutorialTestid } from "./testids.ts";
import { COACH_HOLD, createCoachTracker, suggestedAction, type CoachSource, type CoachTracker } from "./tracker.ts";

const VANILLA = "core-008";

const SCRIPT: LessonScript = {
  lessonId: "fake",
  steps: [
    { id: "welcome", kind: "info", title: "Welcome", text: "These cards are your hand.", anchor: { kind: "hand" }, holdAi: true },
    {
      id: "play",
      kind: "moment",
      title: "Play a unit",
      text: (ctx) => `You have ${String(ctx.view.you.mana.current)} mana: play Mr. Vanilla.`,
      anchor: { kind: "handCard", defId: VANILLA },
      when: (ctx) => myMain(ctx),
      done: (ctx) => inHand(ctx.view, VANILLA) === undefined,
      expect: (action) => action.type === "play",
    },
    {
      id: "end",
      kind: "moment",
      title: "End your turn",
      text: "Press End turn.",
      anchor: { kind: "endTurn" },
      when: (ctx) => myMain(ctx),
      done: (ctx, since) => ctx.view.turn !== since.turn,
      final: true,
    },
  ],
  tips: [
    {
      id: "fatigue",
      title: "Out of cards",
      text: "Your library is empty.",
      when: (ctx) => ctx.view.you.libraryCount === 0,
      holdAi: true,
    },
  ],
};

type FakeSource = CoachSource & {
  setHold: ReturnType<typeof vi.fn>;
  push(snapshot: PracticeSnapshot): void;
};

function fakeSource(): FakeSource {
  let state: PracticeControllerState = { ...PRACTICE_IDLE_STATE, phase: "playing" };
  const listeners = new Set<() => void>();
  return {
    getState: () => state,
    subscribe(fn) {
      listeners.add(fn);
      return () => {
        listeners.delete(fn);
      };
    },
    setHold: vi.fn<(reason: string, held: boolean) => void>(),
    push(snapshot) {
      state = { ...state, snapshot };
      for (const fn of [...listeners]) fn();
    },
  };
}

const PLAY: ActionBody = { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } };

function myTurn(turn: number, over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    turn,
    active: "p1",
    you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: VANILLA, cost: 1 })] }),
    ...over,
  });
}

function snap(view: PlayerView, legal: ActionBody[] = [PLAY, { type: "endTurn" }], aiToAct = false): PracticeSnapshot {
  return { view, legal, aiToAct, error: null };
}

function boardWith(ids: readonly string[]): HTMLElement {
  const root = document.createElement("div");
  root.setAttribute("data-testid", "fake-board");
  for (const [index, id] of ids.entries()) {
    const element = document.createElement("button");
    element.setAttribute("data-testid", id);
    element.textContent = id;
    element.getBoundingClientRect = () =>
      ({ left: 100 + 120 * index, top: 500, width: 100, height: 140, right: 200 + 120 * index, bottom: 640, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
    root.appendChild(element);
  }
  document.body.appendChild(root);
  return root;
}

let tracker: CoachTracker | null = null;

type DockStub = { set(matches: boolean): void; restore(): void };
let dockStub: DockStub | null = null;

/** Phone layouts as `matchMedia(COACH_DOCK_QUERY)` reports them; `set` fires the query's `change`. */
function phoneLayout(matches: boolean): DockStub {
  const listeners = new Set<() => void>();
  let now = matches;
  const original = window.matchMedia;
  window.matchMedia = ((query: string) => {
    if (query !== COACH_DOCK_QUERY) return original(query);
    return {
      media: query,
      get matches() {
        return now;
      },
      onchange: null,
      addEventListener: (_type: string, fn: () => void) => listeners.add(fn),
      removeEventListener: (_type: string, fn: () => void) => listeners.delete(fn),
      addListener: (fn: () => void) => listeners.add(fn),
      removeListener: (fn: () => void) => listeners.delete(fn),
      dispatchEvent: () => false,
    } as unknown as MediaQueryList;
  }) as typeof window.matchMedia;
  dockStub = {
    set(next) {
      now = next;
      for (const fn of [...listeners]) fn();
    },
    restore() {
      window.matchMedia = original;
    },
  };
  return dockStub;
}

function textHeights(scrollHeight: number, clientHeight: number): void {
  const text = bubble().querySelector(".coach__text");
  if (!(text instanceof HTMLElement)) throw new Error("the coach has no text");
  Object.defineProperty(text, "scrollHeight", { configurable: true, get: () => scrollHeight });
  Object.defineProperty(text, "clientHeight", { configurable: true, get: () => clientHeight });
  act(() => {
    window.dispatchEvent(new Event("resize"));
  });
}

/** Its display shows a microtask later, once the board has marked what it animates (Coach.tsx `useCaughtUp`). */
async function arrive(source: FakeSource, snapshot: PracticeSnapshot): Promise<void> {
  await act(async () => {
    source.push(snapshot);
    await Promise.resolve();
  });
}

function mount(source: FakeSource, root: HTMLElement | null): ReturnType<typeof render> {
  tracker = createCoachTracker(source, SCRIPT);
  return render(<Coach tracker={tracker} boardRoot={root} />);
}

function bubble(): HTMLElement {
  return screen.getByTestId(tutorialTestid.coach);
}

/** The bubble's buttons by text. No Skip step (R314): at most "Got it". */
function buttonsInBubble(): string[] {
  return within(bubble())
    .queryAllByRole("button")
    .map((button) => button.textContent ?? "");
}

beforeEach(() => {
  resetIds();
});

afterEach(() => {
  cleanup();
  dockStub?.restore();
  dockStub = null;
  tracker?.dispose();
  tracker = null;
  document.body.innerHTML = "";
  setReducedMotion(false);
  vi.useRealTimers();
});

describe("the coach bubble", () => {
  it("shows the step's title and text, which step it is, and what it points at", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you", "hand-card-h1", "end-turn"]);
    mount(source, root);

    const el = bubble();
    expect(el).toHaveAttribute("data-coach-mode", "step");
    expect(el).toHaveAttribute("data-coach-step", "welcome");
    expect(el).toHaveAttribute("data-coach-anchor", "hand-you");
    expect(el).toHaveAttribute("role", "region");
    expect(screen.getByRole("heading", { name: "Welcome" })).toBeInTheDocument();
    expect(el).toHaveAccessibleName("Welcome");
    expect(el).toHaveTextContent("These cards are your hand.");
    expect(el).toHaveTextContent("1 / 3");
    expect(el.querySelector('[aria-live="polite"]')).toHaveTextContent("These cards are your hand.");
    expect(screen.getByTestId(tutorialTestid.coachAck)).toHaveTextContent("Got it");
    expect(buttonsInBubble()).toEqual(["Got it"]);
  });

  it("#7060 the visible step counter reads in the reader's digits, and so does its aria-label (#7124)", () => {
    const restore = writeArabicDigits();
    try {
      const source = fakeSource();
      source.push(snap(myTurn(1)));
      mount(source, boardWith(["hand-you", "hand-card-h1", "end-turn"]));
      const el = bubble();
      expect(el).toHaveTextContent(`${arabicDigits(1)} / ${arabicDigits(3)}`);
      expect(el).not.toHaveTextContent("1 / 3");
      expect(el.querySelector(`[aria-label="Step ${arabicDigits(1)} of ${arabicDigits(3)}"]`)).not.toBeNull();
      expect(el.querySelector('[aria-label="Step 1 of 3"]')).toBeNull();
    } finally {
      restore();
    }
  });

  it("Got it completes an info step, and the next step's text is read off the view", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you", "hand-card-h1"]));

    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-coach-anchor", "hand-card-h1");
    expect(bubble()).toHaveTextContent("You have 4 mana: play Mr. Vanilla.");
    expect(bubble()).toHaveTextContent("2 / 3");
    expect(screen.queryByTestId(tutorialTestid.coachAck)).toBeNull();
  });

  it("offers no Skip step: an info step and a tip have Got it alone, and a moment with no hint to ask for has no button", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));

    expect(buttonsInBubble()).toEqual(["Got it"]);
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(buttonsInBubble()).toEqual([]);
    await arrive(source, snap(myTurn(1, { you: emptySide("p1", { libraryCount: 0, hand: [card({ instanceId: "h1", defId: VANILLA, cost: 1 })] }) })));
    expect(bubble()).toHaveAttribute("data-coach-mode", "tip");
    expect(buttonsInBubble()).toEqual(["Got it"]);
    expect(screen.queryByTestId("coach-skip")).toBeNull();
    expect(screen.queryByRole("button", { name: /skip/i })).toBeNull();
    expect(tracker?.getState().coach.outcomes).toEqual({ welcome: "done" });
  });

  it("a step done on the board moves on by itself when the next snapshot shows it", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");

    await arrive(source, snap(myTurn(1, { you: emptySide("p1", { hand: [] }) }), [{ type: "endTurn" }]));
    expect(bubble()).toHaveAttribute("data-coach-step", "end");
    expect(bubble()).toHaveAttribute("data-coach-anchor", "end-turn");
  });

  it("rings the anchor's elements, and shows the bubble without a ring when none is on screen", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const { unmount } = mount(source, boardWith(["hand-you"]));
    const ring = screen.getByTestId(tutorialTestid.coachRing);
    expect(ring).toHaveAttribute("aria-hidden", "true");
    // The anchor's box, padded by COACH_RING_PAD_PX all round.
    expect(ring.style.left).toBe("0px");
    expect(ring.style.top).toBe("0px");
    expect(ring.style.translate).toBe("94px 494px");
    expect(ring.style.width).toBe("112px");
    unmount();
    tracker?.dispose();
    document.body.innerHTML = "";

    const bare = fakeSource();
    bare.push(snap(myTurn(1)));
    mount(bare, boardWith([]));
    expect(bubble()).toHaveAttribute("data-coach-anchor", "hand-you");
    expect(screen.queryByTestId(tutorialTestid.coachRing)).toBeNull();
  });

  it("holds the AI while a holdAi step shows, and lets go when it goes, and on dispose", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));
    expect(source.setHold).toHaveBeenLastCalledWith(COACH_HOLD, true);

    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(source.setHold).toHaveBeenLastCalledWith(COACH_HOLD, false);

    await arrive(source, snap(myTurn(1, { you: emptySide("p1", { libraryCount: 0, hand: [card({ instanceId: "h1", defId: VANILLA })] }) })));
    expect(bubble()).toHaveAttribute("data-coach-mode", "tip");
    expect(bubble()).toHaveTextContent("Tip");
    expect(source.setHold).toHaveBeenLastCalledWith(COACH_HOLD, true);
    tracker?.dispose();
    expect(source.setHold).toHaveBeenLastCalledWith(COACH_HOLD, false);
  });

  it("the hold starts with the snapshot, before any render, so the controller cannot schedule the AI first", () => {
    const source = fakeSource();
    tracker = createCoachTracker(source, SCRIPT);
    expect(source.setHold).not.toHaveBeenCalled();
    source.push(snap(myTurn(1)));
    expect(source.setHold).toHaveBeenCalledWith(COACH_HOLD, true);
  });

  it("moves focus to Got it when a step that needs it appears, but never out of an open prompt", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));
    expect(screen.getByTestId(tutorialTestid.coachAck)).toHaveFocus();
    cleanup();
    tracker?.dispose();
    document.body.innerHTML = "";

    const prompt = document.createElement("div");
    prompt.setAttribute("data-testid", "prompt-modal");
    const choice = document.createElement("button");
    choice.textContent = "Keep";
    prompt.appendChild(choice);
    document.body.appendChild(prompt);
    choice.focus();
    const again = fakeSource();
    again.push(snap(myTurn(1)));
    mount(again, null);
    expect(choice).toHaveFocus();
  });

  it("keeps the focus in the bubble when Got it goes, and Escape does nothing", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));
    const ack = screen.getByTestId(tutorialTestid.coachAck);
    ack.focus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(bubble()).toHaveAttribute("data-coach-step", "welcome");
    fireEvent.click(ack);
    expect(bubble()).toHaveFocus();
  });

  it("while it waits on the AI's turn, a slim bubble says so, with no button", () => {
    const source = fakeSource();
    source.push(snap(myTurn(2, { active: "p2" }), [], true));
    mount(source, boardWith([]));
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    const el = bubble();
    expect(el).toHaveAttribute("data-coach-mode", "waiting");
    expect(el).not.toHaveAttribute("data-coach-step");
    expect(el).toHaveTextContent("The AI is taking its turn.");
    expect(el).toHaveAccessibleName("Tutorial coach");
    expect(buttonsInBubble()).toEqual([]);
  });

  it("waits for the board: a newer display shows only once nothing carries data-animating", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you", "hand-card-h1"]);
    mount(source, root);
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");

    root.firstElementChild?.setAttribute("data-animating", "summoned");
    act(() => {
      source.push(snap(myTurn(1, { you: emptySide("p1", { hand: [] }) }), [{ type: "endTurn" }]));
    });
    expect(tracker?.getState().display).toMatchObject({ mode: "step", id: "end" });
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-stale", "true");

    await act(async () => {
      root.firstElementChild?.removeAttribute("data-animating");
      await Promise.resolve();
    });
    expect(bubble()).toHaveAttribute("data-coach-step", "end");
    expect(bubble()).not.toHaveAttribute("data-stale");
  });

  it("a press on a stale bubble answers nothing the player has not seen", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you", "hand-card-h1"]);
    mount(source, root);
    expect(bubble()).toHaveAttribute("data-coach-step", "welcome");

    // The welcome's Got it, pressed while the tip waits behind it, neither dismisses the tip nor completes it.
    root.firstElementChild?.setAttribute("data-animating", "drawn");
    act(() => {
      source.push(snap(myTurn(1, { you: emptySide("p1", { libraryCount: 0, hand: [card({ instanceId: "h1", defId: VANILLA, cost: 1 })] }) })));
    });
    expect(tracker?.getState().display).toMatchObject({ mode: "tip", id: "fatigue" });
    expect(bubble()).toHaveAttribute("data-coach-step", "welcome");
    expect(bubble()).toHaveAttribute("data-stale", "true");
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(tracker?.getState().display).toMatchObject({ mode: "tip", id: "fatigue" });
    expect(tracker?.getState().coach.outcomes).toEqual({});

    await act(async () => {
      root.firstElementChild?.removeAttribute("data-animating");
      await Promise.resolve();
    });
    expect(bubble()).toHaveAttribute("data-coach-mode", "tip");
    expect(bubble()).not.toHaveAttribute("data-stale");
    expect(buttonsInBubble()).toEqual(["Got it"]);
  });

  it("looks at the board a microtask after a snapshot, so an animation the board marks in its next render holds the new display", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you", "hand-card-h1"]);
    mount(source, root);
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");

    // The board draws `data-animating` in the render after the snapshot (Game.tsx plans in a layout
    // effect), here after the coach's own effect has run.
    act(() => {
      source.push(snap(myTurn(1, { you: emptySide("p1", { hand: [] }) }), [{ type: "endTurn" }]));
    });
    root.firstElementChild?.setAttribute("data-animating", "summoned");
    await act(async () => {
      await Promise.resolve();
    });
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-stale", "true");

    await act(async () => {
      root.firstElementChild?.removeAttribute("data-animating");
      await Promise.resolve();
    });
    expect(bubble()).toHaveAttribute("data-coach-step", "end");
  });

  it("waits while the opponent's card is held up (data-showcase), and at most COACH_SHOWCASE_WAIT_MAX_MS", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you", "hand-card-h1"]));
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));

    const showcase = document.createElement("div");
    showcase.setAttribute("data-showcase", "played");
    document.body.appendChild(showcase);
    await arrive(source, snap(myTurn(1, { you: emptySide("p1", { hand: [] }) }), [{ type: "endTurn" }]));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-stale", "true");

    await act(async () => {
      showcase.remove();
      await Promise.resolve();
    });
    expect(bubble()).toHaveAttribute("data-coach-step", "end");

    // A mark that is never cleared holds the coach for the cap and no longer.
    vi.useFakeTimers();
    const stuck = document.createElement("div");
    stuck.setAttribute("data-showcase", "played");
    document.body.appendChild(stuck);
    await arrive(source, snap(myTurn(2), [{ type: "endTurn" }]));
    expect(tracker?.getState().display).toEqual({ mode: "finished" });
    expect(bubble()).toHaveAttribute("data-coach-step", "end");
    expect(bubble()).toHaveAttribute("data-stale", "true");
    act(() => {
      vi.advanceTimersByTime(COACH_SHOWCASE_WAIT_MAX_MS - 1);
    });
    expect(bubble()).toHaveAttribute("data-stale", "true");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.queryByTestId(tutorialTestid.coach)).toBeNull();
  });

  it("rings an anchor the board draws a frame after the display, before the next tick", () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame"] });
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith([]);
    mount(source, root);
    expect(screen.queryByTestId(tutorialTestid.coachRing)).toBeNull();

    act(() => {
      boardWith(["hand-you"]);
      vi.advanceTimersToNextFrame();
    });
    expect(screen.getByTestId(tutorialTestid.coachRing)).toBeInTheDocument();
    expect(vi.getTimerCount()).toBeGreaterThan(0);
    expect(COACH_TRACK_INTERVAL_MS).toBeGreaterThan(16);
  });

  it("draws no ring round an anchor under the open prompt, and one round an anchor inside it or clear of it", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you"]);
    // A phone's picker sheet over the bottom of the screen, where the hand is (boardWith: top 500).
    const sheet = document.createElement("div");
    sheet.setAttribute("data-testid", "prompt-modal");
    sheet.getBoundingClientRect = () =>
      ({ left: 0, top: 450, width: 1280, height: 270, right: 1280, bottom: 720, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
    document.body.appendChild(sheet);
    mount(source, root);
    expect(bubble()).toHaveAttribute("data-coach-anchor", "hand-you");
    expect(screen.queryByTestId(tutorialTestid.coachRing)).toBeNull();

    act(() => {
      sheet.appendChild(root.firstElementChild as Element);
      window.dispatchEvent(new Event("resize"));
    });
    expect(screen.getByTestId(tutorialTestid.coachRing)).toBeInTheDocument();

    act(() => {
      root.appendChild(sheet.firstElementChild as Element);
      sheet.getBoundingClientRect = () =>
        ({ left: 1000, top: 100, width: 260, height: 300, right: 1260, bottom: 400, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
      window.dispatchEvent(new Event("resize"));
    });
    expect(screen.getByTestId(tutorialTestid.coachRing)).toBeInTheDocument();
  });

  it("waiting on the player's own turn, says it is their move; on the AI's turn it says so; neither has a button", async () => {
    const script: LessonScript = {
      lessonId: "later",
      steps: [{ id: "later", kind: "moment", title: "Later", text: "Not yet.", when: () => false, final: true }],
      tips: [],
    };
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    tracker = createCoachTracker(source, script);
    render(<Coach tracker={tracker} boardRoot={boardWith([])} />);
    expect(bubble()).toHaveAttribute("data-coach-mode", "waiting");
    expect(bubble()).toHaveTextContent("Your move: play cards and attack, then press End turn.");
    expect(buttonsInBubble()).toEqual([]);

    await arrive(source, snap(myTurn(1, { active: "p2" }), [], true));
    expect(bubble()).toHaveTextContent("The AI is taking its turn.");
    expect(bubble()).not.toHaveTextContent("Your move");
    expect(buttonsInBubble()).toEqual([]);
  });

  it("shows nothing once the game is over", async () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith([]));
    await arrive(source, snap(myTurn(1, { result: { winner: "p1", reason: "hero-death" } }), []));
    expect(screen.queryByTestId(tutorialTestid.coach)).toBeNull();
    expect(screen.queryByTestId(tutorialTestid.coachRing)).toBeNull();
    expect(source.setHold).toHaveBeenLastCalledWith(COACH_HOLD, false);
  });

  it("reads each snapshot's new events only once, and the first snapshot's as none", () => {
    const source = fakeSource();
    const seen: (readonly GameEvent[])[] = [];
    const script: LessonScript = {
      lessonId: "events",
      steps: [{ id: "watch", kind: "moment", title: "Watch", text: "", done: (ctx) => (seen.push(ctx.fresh), false) }],
      tips: [],
    };
    const drawn: GameEvent = { type: "drawn", player: "p1", instanceId: "h9", defId: "core-008" };
    source.push(snap(myTurn(1, { events: [drawn] })));
    tracker = createCoachTracker(source, script);
    source.push(snap(myTurn(1, { events: [drawn, { ...drawn, instanceId: "h10" } as GameEvent] })));
    expect(seen).toEqual([[], [{ ...drawn, instanceId: "h10" }]]);
  });

  it("names the action the showing step expects, for the dev handle", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    tracker = createCoachTracker(source, SCRIPT);
    expect(suggestedAction(SCRIPT, tracker.getState())).toBeNull();
    tracker.ack();
    expect(suggestedAction(SCRIPT, tracker.getState())).toEqual(PLAY);
  });
});

describe("the coach on a phone: a panel between the HUD and the board", () => {
  it("R2434003 docks to a corner on a desktop, never the middle of the board, and is a panel in the page on the board's phone layouts", () => {
    phoneLayout(false);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const { unmount } = mount(source, boardWith(["hand-you"]));
    expect(bubble()).toHaveAttribute("data-coach-dock", "float");
    expect(bubble()).toHaveClass("coach--float");
    expect(bubble().getAttribute("data-coach-side")).toMatch(/^dock-(top|bottom)-(left|right)$/);
    expect(bubble().style.left).not.toBe("");
    unmount();
    tracker?.dispose();
    dockStub?.restore();
    document.body.innerHTML = "";

    phoneLayout(true);
    const phone = fakeSource();
    phone.push(snap(myTurn(1)));
    mount(phone, boardWith(["hand-you"]));
    const el = bubble();
    expect(el).toHaveAttribute("data-coach-dock", "panel");
    expect(el).toHaveClass("coach--panel");
    // Over the board's edge (#7906), not a float's corner.
    expect(el).not.toHaveAttribute("data-coach-side");
    expect(el).toHaveAttribute("data-panel-side", "top");
    expect(el.style.translate).toBe("");
    expect(el).toHaveAttribute("data-placed", "true");
    expect(el).toHaveAttribute("data-coach-mode", "step");
    expect(el).toHaveAttribute("data-coach-step", "welcome");
    expect(el).toHaveAttribute("data-coach-anchor", "hand-you");
    expect(el).toHaveAccessibleName("Welcome");
    expect(el).toHaveTextContent("These cards are your hand.");
    expect(el).toHaveTextContent("1 / 3");
    expect(buttonsInBubble()).toEqual(["Got it"]);
    expect(screen.getByTestId(tutorialTestid.coachAck)).toHaveFocus();
    const phoneRing = screen.getByTestId(tutorialTestid.coachRing);
    expect(phoneRing.style.left).toBe("0px");
    expect(phoneRing.style.top).toBe("0px");
    expect(phoneRing.style.translate).toBe("94px 494px");
  });

  it("#7701 the ring sits at the origin and rides translate, never left/top", () => {
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you"]));
    const ring = screen.getByTestId(tutorialTestid.coachRing);
    expect(ring.style.left).toBe("0px");
    expect(ring.style.top).toBe("0px");
    expect(ring.style.translate).toBe("94px 494px");
    expect(ring.style.width).toBe("112px");
  });

  it("#7701 the float bubble sits at the origin and rides translate", () => {
    phoneLayout(false);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you"]));
    const el = bubble();
    expect(el.style.left).toBe("0px");
    expect(el.style.top).toBe("0px");
    expect(el.style.translate).toMatch(/^-?\d+(\.\d+)?px -?\d+(\.\d+)?px$/);
  });

  it("#7701 the coach stylesheet transitions translate from the origin, never left/top", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "tutorial.css"), "utf8");
    const ring = /\n\.coach-ring \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(ring).toMatch(/left:\s*0;/);
    expect(ring).toMatch(/top:\s*0;/);
    expect(ring).toMatch(/transition:\s*translate /);
    expect(ring).toMatch(/will-change:\s*translate;/);
    expect(ring).not.toMatch(/transition:[^;]*(left|top)/);
    expect(ring).not.toMatch(/will-change:[^;]*(left|top)/);
    const float = /\n\.coach \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(float).toMatch(/left:\s*0;/);
    expect(float).toMatch(/top:\s*0;/);
    expect(float).toMatch(/transition:\s*translate /);
    expect(float).toMatch(/will-change:\s*translate;/);
    expect(float).not.toMatch(/transition:[^;]*(left|top)/);
    expect(float).not.toMatch(/will-change:[^;]*(left|top)/);
  });

  it("switches live as the phone turns or the window is resized, and keeps the step and the focus", () => {
    const dock = phoneLayout(false);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you"]));
    const ack = screen.getByTestId(tutorialTestid.coachAck);
    expect(ack).toHaveFocus();
    expect(bubble()).toHaveAttribute("data-coach-dock", "float");

    act(() => {
      dock.set(true);
    });
    expect(bubble()).toHaveAttribute("data-coach-dock", "panel");
    expect(bubble()).toHaveAttribute("data-coach-step", "welcome");
    // The same element, so focus stays.
    expect(screen.getByTestId(tutorialTestid.coachAck)).toBe(ack);
    expect(ack).toHaveFocus();

    act(() => {
      dock.set(false);
    });
    expect(bubble()).toHaveAttribute("data-coach-dock", "float");
  });

  it("clamps a long text with More, which shows it all and Less folds again; a new step starts folded", () => {
    phoneLayout(true);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you", "hand-card-h1"]));
    expect(bubble()).toHaveAttribute("data-expanded", "false");
    textHeights(36, 36);
    expect(screen.queryByRole("button", { name: "More" })).toBeNull();

    textHeights(72, 54);
    const more = screen.getByRole("button", { name: "More" });
    expect(more).toHaveAttribute("aria-expanded", "false");
    expect(more).toHaveAttribute("aria-controls", bubble().querySelector(".coach__text")?.id);
    fireEvent.click(more);
    expect(bubble()).toHaveAttribute("data-expanded", "true");
    const less = screen.getByRole("button", { name: "Less" });
    expect(less).toBe(more);
    expect(less).toHaveAttribute("aria-expanded", "true");
    // Unfolded, the text no longer runs over, and Less stays.
    textHeights(72, 72);
    expect(screen.getByRole("button", { name: "Less" })).toBe(more);
    // The same button says More again, so a keyboard user's focus stays on it.
    textHeights(72, 54);
    fireEvent.click(less);
    expect(bubble()).toHaveAttribute("data-expanded", "false");
    expect(screen.getByRole("button", { name: "More" })).toBe(more);

    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(bubble()).toHaveAttribute("data-expanded", "true");
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-expanded", "false");
  });

  it("#7906 a phone's panel stands over the board under the HUD, and above the hand when it points at the top", () => {
    phoneLayout(true);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    const root = boardWith(["hand-you", "hand-card-h1"]);
    const card = root.querySelector('[data-testid="hand-card-h1"]');
    if (!(card instanceof HTMLElement)) throw new Error("the board has no card");
    card.getBoundingClientRect = () => ({ left: 100, top: 70, width: 100, height: 140, right: 200, bottom: 210, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
    mount(source, root);
    expect(bubble()).toHaveAttribute("data-panel-side", "top");
    expect(bubble().style.bottom).toBe("");
    // The next step points at a card under the top spot: the panel moves above the hand.
    Object.defineProperty(bubble(), "offsetHeight", { configurable: true, get: () => 100 });
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    expect(bubble()).toHaveAttribute("data-coach-step", "play");
    expect(bubble()).toHaveAttribute("data-panel-side", "bottom");
    expect(bubble().style.top).toBe("");
    expect(bubble().style.bottom).toBe(`${String(window.innerHeight - 500 + COACH_PANEL_GAP_PX)}px`);
  });

  it("never offers More on a floating bubble, which shows its whole text", () => {
    phoneLayout(false);
    const source = fakeSource();
    source.push(snap(myTurn(1)));
    mount(source, boardWith(["hand-you"]));
    textHeights(72, 54);
    expect(screen.queryByRole("button", { name: "More" })).toBeNull();
    expect(bubble()).not.toHaveAttribute("data-expanded");
  });

  it("keeps the waiting line in the panel while the AI plays, with no button", () => {
    phoneLayout(true);
    const source = fakeSource();
    source.push(snap(myTurn(2, { active: "p2" }), [], true));
    mount(source, boardWith([]));
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    const el = bubble();
    expect(el).toHaveAttribute("data-coach-dock", "panel");
    expect(el).toHaveAttribute("data-coach-mode", "waiting");
    expect(el).toHaveClass("coach--slim");
    expect(el).toHaveTextContent("The AI is taking its turn.");
    expect(buttonsInBubble()).toEqual([]);
    expect(screen.queryByTestId(tutorialTestid.coachRing)).toBeNull();
  });
});
