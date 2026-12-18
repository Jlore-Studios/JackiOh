// A prompt's options are dragged as well as clicked (`./OptionDrag.tsx`, R658): a press past
// the threshold lifts the option, a release outside the panel clicks it. The drags are proved
// through the prompt suites; here the layer's idle mount is pinned.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __resetSettingsForTests } from "../../settings/index.ts";
import OptionDrag from "./OptionDrag.tsx";

/** `requestAnimationFrame` held until a test flushes it, as `DragLayer.raf.test.tsx` holds it. */
let frames: Map<number, FrameRequestCallback>;
let nextFrame = 1;

function flushFrames(): void {
  const pending = [...frames.values()];
  frames.clear();
  for (const callback of pending) callback(performance.now());
}

beforeEach(() => {
  __resetSettingsForTests();
  frames = new Map();
  nextFrame = 1;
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
  vi.restoreAllMocks();
  document.documentElement.removeAttribute("data-dragging");
  localStorage.clear();
  __resetSettingsForTests();
});

describe("OptionDrag idle", () => {
  it("mounts with no drag drawn", () => {
    render(<OptionDrag />);
    expect(screen.queryByTestId("drag-layer")).toBeNull();
    expect(screen.queryByTestId("drag-option-ghost")).toBeNull();
  });
});

describe("#7502 the option ghost", () => {
  it("#7502 the option ghost rides translate, never left/top", () => {
    render(
      <>
        <div data-testid="prompt-modal">
          <button type="button" data-testid="prompt-option-foo" aria-label="Foo">
            Foo
          </button>
        </div>
        <OptionDrag />
      </>,
    );
    const panel = screen.getByTestId("prompt-modal");
    panel.getBoundingClientRect = () => ({
      left: 100,
      top: 300,
      right: 500,
      bottom: 600,
      width: 400,
      height: 300,
      x: 100,
      y: 300,
      toJSON: () => ({}),
    });
    const option = screen.getByTestId("prompt-option-foo");
    fireEvent.pointerDown(option, { pointerId: 1, button: 0, clientX: 200, clientY: 400 });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 300, clientY: 100 });

    const ghost = screen.getByTestId("drag-option-ghost");
    expect(ghost.style.translate).toBe("300px 100px");
    expect(ghost.style.left).toBe("");
    expect(ghost.style.top).toBe("");

    // A move that changes nothing but the pointer rides the frame tick: the write lands on flush.
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 320, clientY: 120 });
    expect(frames.size).toBe(1);
    flushFrames();
    const moved = screen.getByTestId("drag-option-ghost");
    expect(moved.style.translate).toBe("320px 120px");
    expect(moved.style.left).toBe("");
    expect(moved.style.top).toBe("");
  });
});

describe("#8299 the option ghost rides the frame tick, not a render per move", () => {
  let commits = 0;

  function setup(): HTMLElement {
    commits = 0;
    render(
      <>
        <div data-testid="prompt-modal">
          <button type="button" data-testid="prompt-option-foo" aria-label="Foo">
            Foo
          </button>
        </div>
        <Profiler
          id="option-drag"
          onRender={() => {
            commits += 1;
          }}
        >
          <OptionDrag />
        </Profiler>
      </>,
    );
    const panel = screen.getByTestId("prompt-modal");
    panel.getBoundingClientRect = () => ({
      left: 100,
      top: 300,
      right: 500,
      bottom: 600,
      width: 400,
      height: 300,
      x: 100,
      y: 300,
      toJSON: () => ({}),
    });
    return screen.getByTestId("prompt-option-foo");
  }

  function press(option: HTMLElement): void {
    fireEvent.pointerDown(option, { pointerId: 1, button: 0, clientX: 200, clientY: 400 });
  }

  function move(x: number, y: number): void {
    fireEvent.pointerMove(window, { pointerId: 1, clientX: x, clientY: y });
  }

  it("#8299 thirty option moves coalesce into one frame write, and the latest wins", () => {
    const option = setup();
    press(option);
    // Outside the panel, so the drop stays valid while the pointer roams.
    move(300, 100);
    expect(screen.getByTestId("drag-option-ghost")).toHaveAttribute("data-valid", "true");
    commits = 0;

    // Thirty moves in one frame, none of them changing what the drop would do.
    for (let step = 1; step <= 30; step += 1) move(300 + step, 100 + step);
    // One frame was scheduled no matter how many moves arrived.
    expect(frames.size).toBe(1);
    expect(commits).toBe(0);
    flushFrames();
    expect(frames.size).toBe(0);

    // The tick wrote the latest pointer straight to the ghost, with no render between.
    const ghost = screen.getByTestId("drag-option-ghost");
    expect(ghost.style.translate).toBe("330px 130px");
    expect(ghost.style.left).toBe("");
    expect(ghost.style.top).toBe("");
    expect(commits).toBe(0);
  });

  it("#8299 a move back over the panel renders the flip and drops the older frame", () => {
    const option = setup();
    press(option);
    move(300, 100);
    move(310, 110);
    expect(frames.size).toBe(1);
    commits = 0;

    // Back over the panel: what the drop would do changes, so the ghost renders the flip itself.
    move(300, 400);
    expect(frames.size).toBe(0);
    expect(commits).toBe(1);
    const ghost = screen.getByTestId("drag-option-ghost");
    expect(ghost).toHaveAttribute("data-valid", "false");
    expect(ghost.style.translate).toBe("300px 400px");
    flushFrames();
    expect(ghost.style.translate).toBe("300px 400px");
    expect(commits).toBe(1);
  });

  it("#8299 without a frame clock moves still land on the latest pointer, with no render", () => {
    const option = setup();
    const frame = window.requestAnimationFrame;
    const cancel = window.cancelAnimationFrame;
    Object.defineProperty(window, "requestAnimationFrame", { value: undefined, configurable: true, writable: true });
    Object.defineProperty(window, "cancelAnimationFrame", { value: undefined, configurable: true, writable: true });
    try {
      press(option);
      move(300, 100);
      commits = 0;

      for (let step = 1; step <= 10; step += 1) move(300 + step, 100 + step);
      expect(screen.getByTestId("drag-option-ghost").style.translate).toBe("310px 110px");
      expect(commits).toBe(0);
    } finally {
      Object.defineProperty(window, "requestAnimationFrame", { value: frame, configurable: true, writable: true });
      Object.defineProperty(window, "cancelAnimationFrame", { value: cancel, configurable: true, writable: true });
    }
  });

  it("#8299 a cancel drops the pending frame", () => {
    const option = setup();
    press(option);
    move(300, 100);
    move(310, 110);
    expect(frames.size).toBe(1);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(frames.size).toBe(0);
    expect(() => flushFrames()).not.toThrow();
    expect(screen.queryByTestId("drag-option-ghost")).toBeNull();
  });

  it("#8299 a release drops the pending frame", () => {
    const option = setup();
    press(option);
    move(300, 100);
    move(310, 110);
    expect(frames.size).toBe(1);
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: 310, clientY: 110 });
    expect(frames.size).toBe(0);
    expect(() => flushFrames()).not.toThrow();
    expect(screen.queryByTestId("drag-option-ghost")).toBeNull();
  });
});
