// #7125: the drag ghost and arrow ride the pointer through direct position writes paced to the
// display, while React re-renders only when what the drag means changes. These tests pin that
// split: many moves in one frame schedule one write and no re-render of the layer, while a spot
// or validity change still re-renders, and settle/release/return keep their behaviour.

import type { ActionBody, PlayerView } from "@jackioh/shared";
import { act, cleanup, createEvent, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Profiler, useState, type ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { IDLE, type Interaction } from "../actions.ts";
import { __resetSettingsForTests } from "../../settings/index.ts";
import { baseView, card, emptySide, unit } from "../../test/fixtures.ts";
import DragLayer from "./DragLayer.tsx";
import { DRAG_TILT_SETTLE_MS } from "./tilt.ts";

/** h1 plays in lanes 3 or 4; u1 attacks e1 or the hero. */
function dragView(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "core-008", cost: 3 })],
      units: [unit("p1", { instanceId: "u1" }), null, null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
    }),
  });
}

const LEGAL: readonly ActionBody[] = [
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } },
  { type: "attack", attackerId: "u1", targetId: "e1" },
  { type: "attack", attackerId: "u1", targetId: "hero-p2" },
];

function Harness(props: { view: PlayerView; onCommit: () => void }): ReactElement {
  const { onCommit } = props;
  const [interaction, setInteraction] = useState<Interaction>(IDLE);
  return (
    <div data-testid="board">
      <div data-testid="hand-card-h1">h1</div>
      <div data-testid="zone-you-units-1" data-side="you" data-row="units" data-lane="1">
        <div data-testid="card-u1">u1</div>
      </div>
      <div data-testid="zone-you-units-3" data-side="you" data-row="units" data-lane="3" />
      <div data-testid="zone-you-units-4" data-side="you" data-row="units" data-lane="4" />
      <div data-testid="hero-opponent">hero</div>
      <Profiler
        id="drag-layer"
        onRender={() => {
          onCommit();
        }}
      >
        <DragLayer
          view={props.view}
          legal={LEGAL}
          interaction={interaction}
          onInteraction={setInteraction}
          onAction={() => undefined}
        />
      </Profiler>
    </div>
  );
}

const POINTER = 1;

let under: Element[] = [];
/** `requestAnimationFrame` held until the test flushes, one scheduled frame at a time. */
let frames: Map<number, FrameRequestCallback>;
let nextFrame = 1;

function over(...stack: Element[]): void {
  under = stack;
}

function flushFrames(): void {
  const pending = [...frames.values()];
  frames.clear();
  for (const callback of pending) callback(performance.now());
}

function press(target: Element): void {
  fireEvent.pointerDown(target, { pointerId: POINTER, button: 0, clientX: 200, clientY: 400 });
}

function move(x: number, y: number): void {
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: x, clientY: y });
}

function release(x = 200, y = 400): void {
  fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: x, clientY: y });
}

const el = (testid: string): HTMLElement => screen.getByTestId(testid);

beforeEach(() => {
  under = [];
  frames = new Map();
  nextFrame = 1;
  document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    const id = nextFrame;
    nextFrame += 1;
    frames.set(id, callback);
    return id;
  });
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => {
    frames.delete(id);
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  delete (document as Partial<Document>).elementsFromPoint;
  document.documentElement.removeAttribute("data-dragging");
  localStorage.clear();
  __resetSettingsForTests();
});

describe("#7125 the pointer rides the frame tick, not a render per move", () => {
  it("coalesces many pointermoves into one frame write", () => {
    let commits = 0;
    render(
      <Harness
        view={dragView()}
        onCommit={() => {
          commits += 1;
        }}
      />,
    );
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    commits = 0;

    // Thirty vertical moves in one frame: same x, so no tilt; same spot, so no other change.
    for (let step = 1; step <= 30; step += 1) move(200, 392 - step);
    // One frame was scheduled no matter how many moves arrived.
    expect(frames.size).toBe(1);
    expect(commits).toBe(0);
    flushFrames();
    expect(frames.size).toBe(0);

    // The tick wrote the latest pointer straight to the ghost, with no render between.
    expect(el("drag-ghost").style.translate).toBe("200px 362px");
    expect(commits).toBe(0);
  });

  it("#7502 a flight's frames write translate and never left/top", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    flushFrames();
    expect(el("drag-ghost").style.translate).toBe("200px 392px");
    move(200, 300);
    flushFrames();
    expect(el("drag-ghost").style.translate).toBe("200px 300px");
    expect(el("drag-ghost").style.left).toBe("");
    expect(el("drag-ghost").style.top).toBe("");
    // A render (a new spot) draws the ghost anew: still translate, still no left/top.
    over(el("zone-you-units-4"));
    move(420, 180);
    flushFrames();
    expect(el("drag-ghost").style.translate).toBe("420px 180px");
    expect(el("drag-ghost").style.left).toBe("");
    expect(el("drag-ghost").style.top).toBe("");
  });

  it("a spot or validity change still re-renders", () => {
    let commits = 0;
    render(
      <Harness
        view={dragView()}
        onCommit={() => {
          commits += 1;
        }}
      />,
    );
    // A stopped clock: no horizontal step leans the ghost, so only the spot change renders.
    const nowSpy = vi.spyOn(performance, "now").mockImplementation(() => 1000);
    try {
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      commits = 0;

      // Onto a glowing zone: the reticle and validity come back through React state.
      over(el("zone-you-units-4"));
      move(420, 180);
      flushFrames();
      expect(commits).toBeGreaterThan(0);
      expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
      expect(el("drag-ghost")).toHaveAttribute("data-valid", "true");

      // Further moves over the same zone paint nothing new.
      const painted = commits;
      for (let step = 1; step <= 10; step += 1) move(420, 180 - step);
      flushFrames();
      expect(commits).toBe(painted);
      expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
    } finally {
      nowSpy.mockRestore();
    }
  });

  it("an attacker's arrow follows the pointer through the tick", () => {
    let commits = 0;
    render(
      <Harness
        view={dragView()}
        onCommit={() => {
          commits += 1;
        }}
      />,
    );
    over(el("card-u1"));
    press(el("card-u1"));
    over(el("board"));
    move(200, 392);
    commits = 0;
    expect(el("drag-arrow")).toHaveAttribute("data-from", "card-u1");

    const first = el("drag-arrow").querySelector(".drag-arrow-shaft")?.getAttribute("d");
    for (let step = 1; step <= 20; step += 1) move(300 + step, 300);
    expect(frames.size).toBe(1);
    expect(commits).toBe(0);
    flushFrames();

    // Every shaft copy paints the same new curve, and the head sits on the latest pointer.
    const shafts = [
      ...el("drag-arrow").querySelectorAll(".drag-arrow-shaft, .drag-arrow-shadow, .drag-arrow-core"),
    ].map((path) => path.getAttribute("d"));
    expect(shafts.length).toBeGreaterThan(0);
    expect(new Set(shafts).size).toBe(1);
    expect(shafts[0]).not.toBe(first);
    expect(el("drag-arrow").querySelector(".drag-arrow-head")?.getAttribute("points")).toMatch(/^320,300 /);

    // Onto the glowing hero: the arrow locks through React state, with no head past the reticle.
    over(el("hero-opponent"));
    move(600, 60);
    flushFrames();
    expect(el("drag-reticle")).toHaveAttribute("data-target", "hero-opponent");
    expect(el("drag-arrow")).toHaveAttribute("data-valid", "true");
    expect(el("drag-arrow").querySelector(".drag-arrow-head")).toBeNull();
  });

  it("the tilt settle timer still flattens the ghost", () => {
    vi.useFakeTimers();
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    let now = 1000;
    const nowSpy = vi.spyOn(performance, "now").mockImplementation(() => now);
    try {
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      // A fast horizontal step leans the ghost all the way over, through a render.
      now += 16;
      move(260, 392);
      flushFrames();
      expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).toBe("14deg");

      // With the pointer stopped, the settle timer lays the ghost flat again.
      now += DRAG_TILT_SETTLE_MS + 50;
      act(() => {
        vi.advanceTimersByTime(DRAG_TILT_SETTLE_MS + 50);
      });
      expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).toBe("0deg");
      expect(el("drag-ghost").style.translate).toBe("260px 392px");
    } finally {
      nowSpy.mockRestore();
      vi.useRealTimers();
    }
  });

  it("without a frame clock the pointer still rides the drag, with no render", () => {
    let commits = 0;
    render(
      <Harness
        view={dragView()}
        onCommit={() => {
          commits += 1;
        }}
      />,
    );
    const frame = window.requestAnimationFrame;
    const cancel = window.cancelAnimationFrame;
    Object.defineProperty(window, "requestAnimationFrame", { value: undefined, configurable: true, writable: true });
    Object.defineProperty(window, "cancelAnimationFrame", { value: undefined, configurable: true, writable: true });
    try {
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      commits = 0;

      for (let step = 1; step <= 10; step += 1) move(200, 392 - step);
      expect(el("drag-ghost").style.translate).toBe("200px 382px");
      expect(commits).toBe(0);
    } finally {
      Object.defineProperty(window, "requestAnimationFrame", { value: frame, configurable: true, writable: true });
      Object.defineProperty(window, "cancelAnimationFrame", { value: cancel, configurable: true, writable: true });
    }
  });

  it("a release over nothing still ends the flight and drops the tick", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    for (let step = 1; step <= 5; step += 1) move(200, 392 - step);
    expect(frames.size).toBe(1);

    release(200, 387);
    flushFrames();
    expect(frames.size).toBe(0);
    expect(document.documentElement).not.toHaveAttribute("data-dragging");
    // The flight is gone: either fully, or springing home when motion allows it.
    expect(screen.queryByTestId("drag-ghost") === null || screen.queryByTestId("drag-returning") !== null).toBe(true);
  });
});

/** Lays `element` out at this box: jsdom gives every element a zero box. */
function boxed(element: Element, left: number, top: number, width: number, height: number): void {
  element.getBoundingClientRect = () => ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) });
}

/** A pointermove the page sends outside React's `act`, so React renders it later, as a browser may after the next frame. */
function moveUnbatched(x: number, y: number): void {
  const event = createEvent.pointerMove(window, { pointerId: POINTER, clientX: x, clientY: y });
  window.dispatchEvent(event);
}

describe("#7125 the frame tick and the renders take turns", () => {
  it("#7125 an arrow locked on a target stays on its reticle while the pointer moves within it", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    boxed(el("card-u1"), 100, 500, 80, 100);
    boxed(el("hero-opponent"), 300, 20, 120, 160);
    over(el("card-u1"));
    press(el("card-u1"));
    over(el("board"));
    move(200, 392);
    over(el("hero-opponent"));
    move(360, 100);
    const shaft = (): string | null | undefined => el("drag-arrow").querySelector(".drag-arrow-shaft")?.getAttribute("d");
    const locked = shaft();

    for (let step = 1; step <= 5; step += 1) move(360 + step, 100 + step);
    expect(frames.size).toBe(1);
    flushFrames();

    // The tick redraws the arrow onto the reticle, as the render did: still no head past it.
    expect(shaft()).toBe(locked);
    expect(el("drag-arrow").querySelector(".drag-arrow-head")).toBeNull();
    expect(el("drag-reticle")).toHaveAttribute("data-target", "hero-opponent");
  });

  it("#7125 a render drops the frame an older move scheduled, so the ghost is not set back", () => {
    const nowSpy = vi.spyOn(performance, "now").mockImplementation(() => 1000);
    try {
      render(<Harness view={dragView()} onCommit={() => undefined} />);
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      move(200, 380);
      expect(frames.size).toBe(1);

      // Onto a glowing zone: a render, which draws the ghost at the latest pointer itself.
      over(el("zone-you-units-4"));
      move(420, 180);
      expect(frames.size).toBe(0);
      flushFrames();
      expect(el("drag-ghost").style.translate).toBe("420px 180px");
    } finally {
      nowSpy.mockRestore();
    }
  });

  it("#7125 a release leaves no frame scheduled", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    move(200, 380);
    expect(frames.size).toBe(1);
    release(200, 380);
    expect(frames.size).toBe(0);
  });

  it("#7125 without a frame clock a move onto a new spot still renders", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    const frame = window.requestAnimationFrame;
    const cancel = window.cancelAnimationFrame;
    Object.defineProperty(window, "requestAnimationFrame", { value: undefined, configurable: true, writable: true });
    Object.defineProperty(window, "cancelAnimationFrame", { value: undefined, configurable: true, writable: true });
    try {
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      move(200, 380);
      over(el("zone-you-units-4"));
      move(420, 180);
      expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
      expect(el("drag-ghost").style.translate).toBe("420px 180px");
    } finally {
      Object.defineProperty(window, "requestAnimationFrame", { value: frame, configurable: true, writable: true });
      Object.defineProperty(window, "cancelAnimationFrame", { value: cancel, configurable: true, writable: true });
    }
  });

  it("#7125 a frame that comes before the drag's first render writes nothing, and the drag goes on", async () => {
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const wasAct = env.IS_REACT_ACT_ENVIRONMENT;
    for (const source of ["hand-card-h1", "card-u1"]) {
      render(<Harness view={dragView()} onCommit={() => undefined} />);
      over(el(source));
      press(el(source));
      over(el("board"));
      env.IS_REACT_ACT_ENVIRONMENT = false;
      try {
        // The lift and a move after it, neither rendered yet when the frame comes.
        moveUnbatched(200, 392);
        moveUnbatched(200, 380);
        expect(screen.queryByTestId("drag-layer")).toBeNull();
        expect(frames.size).toBe(1);
        expect(() => {
          flushFrames();
        }).not.toThrow();
      } finally {
        env.IS_REACT_ACT_ENVIRONMENT = wasAct;
      }
      await waitFor(() => {
        expect(screen.getByTestId("drag-layer")).toBeInTheDocument();
      });
      over(el("zone-you-units-4"));
      move(420, 180);
      expect(screen.getByTestId("drag-layer")).toBeInTheDocument();
      cleanup();
    }
  });

  it("#7125 a frame that comes between a move onto or off a target and its render leaves the arrow's head as drawn", async () => {
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const wasAct = env.IS_REACT_ACT_ENVIRONMENT;
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    over(el("card-u1"));
    press(el("card-u1"));
    over(el("board"));
    move(200, 392);
    const head = (): Element | null => el("drag-arrow").querySelector(".drag-arrow-head");
    const points = head()?.getAttribute("points");
    expect(points).toMatch(/^200,392 /);

    // Onto the hero, not drawn yet when the frame comes: the head still drawn keeps its points.
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      over(el("hero-opponent"));
      moveUnbatched(360, 100);
      moveUnbatched(361, 101);
      expect(frames.size).toBe(1);
      flushFrames();
      expect(head()?.getAttribute("points")).toBe(points);
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = wasAct;
    }
    await waitFor(() => {
      expect(head()).toBeNull();
    });

    // And off it again: no head is drawn yet when the frame comes, and none is looked for.
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      over(el("board"));
      moveUnbatched(200, 300);
      moveUnbatched(201, 300);
      expect(frames.size).toBe(1);
      expect(() => {
        flushFrames();
      }).not.toThrow();
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = wasAct;
    }
    await waitFor(() => {
      expect(head()).not.toBeNull();
    });
  });
});

describe("#3347 the ghost's lean settles once the pointer rests", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("#3347 each move that leans the ghost restarts its settle wait", () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    let now = 1000;
    const nowSpy = vi.spyOn(performance, "now").mockImplementation(() => now);
    try {
      render(<Harness view={dragView()} onCommit={() => undefined} />);
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      now += 16;
      move(260, 392);
      flushFrames();
      expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).toBe("14deg");

      // Most of the wait, then another fast step: the wait starts over from it.
      now += DRAG_TILT_SETTLE_MS - 10;
      act(() => {
        vi.advanceTimersByTime(DRAG_TILT_SETTLE_MS - 10);
      });
      now += 16;
      move(320, 392);
      act(() => {
        vi.advanceTimersByTime(20);
      });
      // Past the first step's wait, but not the second's: still leaning.
      expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).not.toBe("0deg");
      act(() => {
        vi.advanceTimersByTime(DRAG_TILT_SETTLE_MS);
      });
      expect(el("drag-ghost").style.getPropertyValue("--drag-tilt")).toBe("0deg");
    } finally {
      nowSpy.mockRestore();
    }
  });

  it("#3347 a ghost that never leaned waits on no settle timer", () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    let commits = 0;
    render(
      <Harness
        view={dragView()}
        onCommit={() => {
          commits += 1;
        }}
      />,
    );
    const before = vi.getTimerCount();
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    // Straight up: no horizontal speed, so no lean.
    for (let step = 1; step <= 5; step += 1) move(200, 392 - step);
    expect(vi.getTimerCount()).toBe(before);
    commits = 0;
    act(() => {
      vi.advanceTimersByTime(DRAG_TILT_SETTLE_MS * 2);
    });
    expect(commits).toBe(0);
  });
});

describe("layer states 7207: a pending frame write", () => {
  // docs/implicit-states.md G30
  it("a move that re-renders cancels the frame still pending, so no older pointer is written after the render", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    // A stopped clock: no horizontal step leans the ghost, so only the spot change renders.
    const nowSpy = vi.spyOn(performance, "now").mockImplementation(() => 1000);
    try {
      over(el("hand-card-h1"));
      press(el("hand-card-h1"));
      over(el("board"));
      move(200, 392);
      for (let step = 1; step <= 5; step += 1) move(200, 392 - step);
      expect(frames.size).toBe(1);
      expect(window.cancelAnimationFrame).not.toHaveBeenCalled();

      // Onto a glowing zone: a render, which drops the tick holding (200, 387) before any frame runs.
      over(el("zone-you-units-4"));
      move(420, 180);
      expect(window.cancelAnimationFrame).toHaveBeenCalledTimes(1);
      expect(frames.size).toBe(0);
      expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
      expect(el("drag-ghost").style.left).toBe("420px");
      expect(el("drag-ghost").style.top).toBe("180px");
    } finally {
      nowSpy.mockRestore();
    }
  });

  // docs/implicit-states.md G31
  it("a release or an Escape ends the flight and cancels its pending frame at once, before any frame runs", () => {
    render(<Harness view={dragView()} onCommit={() => undefined} />);
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    for (let step = 1; step <= 5; step += 1) move(200, 392 - step);
    expect(frames.size).toBe(1);

    release(200, 387);
    expect(window.cancelAnimationFrame).toHaveBeenCalledTimes(1);
    expect(frames.size).toBe(0);
    expect(document.documentElement).not.toHaveAttribute("data-dragging");

    // A second drag, ended by Escape with its frame pending: the same.
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    over(el("board"));
    move(200, 392);
    for (let step = 1; step <= 5; step += 1) move(200, 392 - step);
    expect(frames.size).toBe(1);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(window.cancelAnimationFrame).toHaveBeenCalledTimes(2);
    expect(frames.size).toBe(0);
    expect(document.documentElement).not.toHaveAttribute("data-dragging");
  });
});
