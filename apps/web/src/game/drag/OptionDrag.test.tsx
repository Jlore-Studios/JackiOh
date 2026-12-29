// A prompt's options dragged as well as clicked (`./OptionDrag.tsx`, R658): a press past
// the threshold lifts the option, a release outside the panel clicks it.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { __resetSettingsForTests, writeSettings } from "../../settings/index.ts";
import { DRAG_THRESHOLD_PX } from "./model.ts";
import OptionDrag from "./OptionDrag.tsx";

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

    fireEvent.pointerMove(window, { pointerId: 1, clientX: 320, clientY: 120 });
    expect(frames.size).toBe(1);
    flushFrames();
    const moved = screen.getByTestId("drag-option-ghost");
    expect(moved.style.translate).toBe("320px 120px");
    expect(moved.style.left).toBe("");
    expect(moved.style.top).toBe("");
  });
});

describe("#8299 the option ghost rides the frame tick", () => {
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
    move(300, 100);
    expect(screen.getByTestId("drag-option-ghost")).toHaveAttribute("data-valid", "true");
    commits = 0;

    for (let step = 1; step <= 30; step += 1) move(300 + step, 100 + step);
    expect(frames.size).toBe(1);
    expect(commits).toBe(0);
    flushFrames();
    expect(frames.size).toBe(0);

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

const PANEL_RECT = (): DOMRect => ({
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

describe("R658 a prompt's option, pressed, dragged and dropped", () => {
  let errors: unknown[] = [];
  let manualNodes: Element[] = [];
  let clicked = vi.fn();
  let keyed = vi.fn();

  function onError(event: ErrorEvent): void {
    errors.push(event.error);
  }

  beforeEach(() => {
    errors = [];
    manualNodes = [];
    clicked = vi.fn();
    keyed = vi.fn();
    window.addEventListener("error", onError);
  });

  afterEach(() => {
    window.removeEventListener("error", onError);
    for (const node of manualNodes) node.remove();
    expect(errors).toEqual([]);
  });

  function setup(): () => void {
    const { unmount } = render(
      <>
        <div data-testid="prompt-modal" onKeyDown={keyed}>
          <button type="button" data-testid="prompt-option-foo" aria-label="Foo" onClick={clicked}>
            <span data-testid="foo-inner">Bar</span>
          </button>
          <button type="button" data-testid="prompt-option-plain">
            {"  Two \n\t words  "}
          </button>
          <button type="button" data-testid="prompt-option-blank" aria-label="">
            Blank text
          </button>
          <div data-testid="prompt-option-off" aria-disabled="true">
            Off
          </div>
          <button type="button" data-testid="prompt-option-disabled" disabled>
            <span data-testid="disabled-inner">No</span>
          </button>
          <p data-testid="prompt-note">Note</p>
        </div>
        <button type="button" data-testid="prompt-option-out">
          Out
        </button>
        <OptionDrag />
      </>,
    );
    screen.getByTestId("prompt-modal").getBoundingClientRect = PANEL_RECT;
    return unmount;
  }

  function manual(): { option: HTMLButtonElement; onClick: ReturnType<typeof vi.fn> } {
    const panel = document.createElement("div");
    panel.setAttribute("data-testid", "prompt-modal");
    panel.getBoundingClientRect = PANEL_RECT;
    const option = document.createElement("button");
    option.setAttribute("data-testid", "prompt-option-manual");
    const onClick = vi.fn();
    option.addEventListener("click", onClick);
    panel.append(option);
    document.body.append(panel);
    manualNodes.push(panel, option);
    render(<OptionDrag />);
    return { option, onClick };
  }

  const at = (testid: string): HTMLElement => screen.getByTestId(testid);
  const ghost = (): HTMLElement | null => screen.queryByTestId("drag-option-ghost");
  const root = document.documentElement;

  function press(target: Element | Document, init: PointerEventInit = {}): void {
    fireEvent.pointerDown(target, { pointerId: 1, button: 0, clientX: 200, clientY: 400, ...init });
  }

  function move(x: number, y: number, init: PointerEventInit = {}): void {
    fireEvent.pointerMove(window, { pointerId: 1, clientX: x, clientY: y, ...init });
  }

  function release(x: number, y: number, init: PointerEventInit = {}): void {
    fireEvent.pointerUp(window, { pointerId: 1, button: 0, clientX: x, clientY: y, ...init });
  }

  function lift(testid = "prompt-option-foo"): void {
    press(at(testid));
    move(300, 100);
  }

  it("lifts a pressed option past the threshold and puts it back on release", () => {
    setup();
    lift();
    expect(ghost()).toHaveAttribute("data-option", "prompt-option-foo");
    expect(ghost()).toHaveAttribute("data-pointer", "mouse");
    expect(ghost()).toHaveAttribute("data-valid", "true");
    expect(at("drag-layer").style.pointerEvents).toBe("none");
    expect(root).toHaveAttribute("data-dragging", "option");
    expect(at("prompt-option-foo")).toHaveAttribute("data-drag-source", "true");
    release(300, 100);
    expect(ghost()).toBeNull();
    expect(root).not.toHaveAttribute("data-dragging");
    expect(at("prompt-option-foo")).not.toHaveAttribute("data-drag-source");
    expect(window.cancelAnimationFrame).not.toHaveBeenCalled();
  });

  it("lets a plain click through", () => {
    setup();
    expect(fireEvent.click(at("prompt-option-foo"))).toBe(true);
    expect(clicked).toHaveBeenCalledTimes(1);
  });

  it("lifts an option by a press on its inner part", () => {
    setup();
    press(at("foo-inner"));
    move(300, 100);
    expect(ghost()).toHaveAttribute("data-option", "prompt-option-foo");
  });

  it("names the ghost by the option's aria-label, else its text with the spaces collapsed", () => {
    setup();
    for (const [testid, name] of [
      ["prompt-option-foo", "Foo"],
      ["prompt-option-plain", "Two words"],
      ["prompt-option-blank", "Blank text"],
    ] as const) {
      lift(testid);
      expect(ghost()?.textContent).toBe(name);
      release(300, 400);
    }
  });

  it("lifts no press off an option the picker would not take", () => {
    setup();
    move(300, 100);
    release(300, 100);
    for (const target of [document, at("prompt-option-out"), at("prompt-note"), at("prompt-option-off"), at("disabled-inner")]) {
      press(target);
      move(300, 100);
      expect(ghost()).toBeNull();
      expect(root).not.toHaveAttribute("data-dragging");
    }
  });

  it("lifts no press of another button, and such a press drops a held one", () => {
    setup();
    press(at("prompt-option-foo"), { button: 2 });
    move(300, 100);
    expect(ghost()).toBeNull();
    press(at("prompt-option-foo"));
    press(at("prompt-option-foo"), { button: 2 });
    move(300, 100);
    expect(ghost()).toBeNull();
  });

  it("lifts nothing with Drag to play off", () => {
    writeSettings({ dragToPlay: false });
    setup();
    lift();
    expect(ghost()).toBeNull();
  });

  it("lifts at the threshold and not short of it", () => {
    setup();
    const near = Math.floor((DRAG_THRESHOLD_PX - 1) / Math.SQRT2);
    press(at("prompt-option-foo"));
    move(200 + near, 400 + near);
    expect(ghost()).toBeNull();
    move(200 + DRAG_THRESHOLD_PX, 400);
    expect(ghost()).not.toBeNull();
  });

  it("draws a touch drag's ghost for touch", () => {
    setup();
    press(at("prompt-option-foo"), { pointerType: "touch" });
    move(300, 100, { pointerType: "touch" });
    expect(ghost()).toHaveAttribute("data-pointer", "touch");
  });

  it("leaves the press and the drag to the pointer that pressed", () => {
    setup();
    press(at("prompt-option-foo"));
    move(300, 100, { pointerId: 2 });
    release(300, 100, { pointerId: 2 });
    expect(ghost()).toBeNull();
    move(300, 100);
    move(300, 400, { pointerId: 2 });
    press(at("prompt-note"), { pointerId: 2 });
    fireEvent.pointerCancel(window, { pointerId: 2 });
    release(300, 100, { pointerId: 2 });
    expect(ghost()).toHaveAttribute("data-valid", "true");
    expect(ghost()?.style.translate).toBe("300px 100px");
    expect(frames.size).toBe(0);
    expect(clicked).not.toHaveBeenCalled();
    release(300, 100);
    expect(clicked).toHaveBeenCalledTimes(1);
  });

  it("forgets a press released, canceled or blurred short of the threshold", () => {
    setup();
    for (const end of [
      () => release(200, 400),
      () => fireEvent.pointerCancel(window, { pointerId: 1 }),
      () => fireEvent.blur(window),
    ]) {
      press(at("prompt-option-foo"));
      end();
      move(300, 100);
      expect(ghost()).toBeNull();
    }
  });

  it("counts a point on the panel's edge as over it", () => {
    setup();
    lift();
    for (const [x, y, valid] of [
      [100, 450, "false"],
      [500, 450, "false"],
      [300, 300, "false"],
      [300, 600, "false"],
      [99, 450, "true"],
      [501, 450, "true"],
      [300, 299, "true"],
      [300, 601, "true"],
    ] as const) {
      move(300, 100);
      move(x, y);
      expect(ghost(), `${x},${y}`).toHaveAttribute("data-valid", valid);
    }
  });

  it("lifts nothing once the pressed option is gone", () => {
    const { option } = manual();
    press(option);
    option.remove();
    move(300, 100);
    expect(ghost()).toBeNull();
    expect(root).not.toHaveAttribute("data-dragging");
  });

  it("drops an option taken out of its panel wherever it is released", () => {
    const { option, onClick } = manual();
    press(option);
    move(300, 100);
    document.body.append(option);
    move(300, 400);
    expect(ghost()).toHaveAttribute("data-valid", "true");
    release(300, 400);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("clicks no option that is gone by the release", () => {
    const { option, onClick } = manual();
    press(option);
    move(300, 100);
    option.remove();
    release(300, 100);
    expect(onClick).not.toHaveBeenCalled();
    expect(ghost()).toBeNull();
  });

  it("clicks the option once on a release outside and swallows the release's click", () => {
    setup();
    lift();
    release(300, 100);
    expect(clicked).toHaveBeenCalledTimes(1);
    expect(fireEvent.click(at("prompt-option-foo"))).toBe(false);
    expect(clicked).toHaveBeenCalledTimes(1);
    expect(fireEvent.click(at("prompt-option-foo"))).toBe(true);
    expect(clicked).toHaveBeenCalledTimes(2);
  });

  it("clicks nothing on a release over the panel's edge and swallows the release's click", () => {
    setup();
    lift();
    release(100, 450);
    expect(clicked).not.toHaveBeenCalled();
    fireEvent.click(at("prompt-option-foo"));
    expect(clicked).not.toHaveBeenCalled();
    fireEvent.click(at("prompt-option-foo"));
    expect(clicked).toHaveBeenCalledTimes(1);
  });

  it("lets the click of the next press or key through when the release's click never came", () => {
    setup();
    lift();
    release(300, 100);
    press(at("prompt-option-foo"));
    fireEvent.click(at("prompt-option-foo"));
    expect(clicked).toHaveBeenCalledTimes(2);
    lift();
    release(300, 100);
    fireEvent.keyDown(at("prompt-option-foo"), { key: "Enter" });
    fireEvent.click(at("prompt-option-foo"));
    expect(clicked).toHaveBeenCalledTimes(4);
  });

  it("cancels on Escape, which goes no further, and leaves other keys and an idle Escape alone", () => {
    setup();
    fireEvent.keyDown(at("prompt-option-foo"), { key: "Escape" });
    expect(keyed).toHaveBeenCalledTimes(1);
    lift();
    fireEvent.keyDown(at("prompt-option-foo"), { key: "a" });
    expect(ghost()).not.toBeNull();
    expect(keyed).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(at("prompt-option-foo"), { key: "Escape" });
    expect(ghost()).toBeNull();
    expect(root).not.toHaveAttribute("data-dragging");
    expect(keyed).toHaveBeenCalledTimes(2);
    expect(clicked).not.toHaveBeenCalled();
  });

  it("cancels on a context menu, which it keeps, and leaves an idle one alone", () => {
    setup();
    expect(fireEvent.contextMenu(at("prompt-option-foo"))).toBe(true);
    lift();
    expect(fireEvent.contextMenu(at("prompt-option-foo"))).toBe(false);
    expect(ghost()).toBeNull();
    expect(clicked).not.toHaveBeenCalled();
  });

  it("cancels on a blur, a pointercancel or another press of its pointer", () => {
    setup();
    for (const end of [
      () => fireEvent.blur(window),
      () => fireEvent.pointerCancel(window, { pointerId: 1 }),
      () => press(document.body),
    ]) {
      lift();
      expect(ghost()).not.toBeNull();
      end();
      expect(ghost()).toBeNull();
      expect(root).not.toHaveAttribute("data-dragging");
      expect(at("prompt-option-foo")).not.toHaveAttribute("data-drag-source");
    }
    expect(clicked).not.toHaveBeenCalled();
  });

  it("refuses a native drag inside a pressed or lifted option and no other", () => {
    setup();
    expect(fireEvent.dragStart(at("foo-inner"))).toBe(true);
    press(at("foo-inner"));
    expect(fireEvent.dragStart(at("prompt-note"))).toBe(true);
    expect(fireEvent.dragStart(at("foo-inner"))).toBe(false);
    move(300, 100);
    expect(fireEvent.dragStart(at("foo-inner"))).toBe(false);
  });

  it("captures the pointer on a lift and lets go of it at the end", () => {
    setup();
    const setCapture = vi.fn();
    const releaseCapture = vi.fn();
    let held = true;
    Object.assign(at("prompt-option-foo"), {
      setPointerCapture: setCapture,
      releasePointerCapture: releaseCapture,
      hasPointerCapture: (id: number) => held && id === 1,
    });
    lift();
    expect(setCapture).toHaveBeenCalledWith(1);
    release(300, 400);
    expect(releaseCapture).toHaveBeenCalledWith(1);
    held = false;
    lift();
    fireEvent.blur(window);
    expect(releaseCapture).toHaveBeenCalledTimes(1);
  });

  it("drops a stale frame's point with no cancelAnimationFrame", () => {
    setup();
    const cancelFrame = window.cancelAnimationFrame;
    Object.defineProperty(window, "cancelAnimationFrame", { value: undefined, configurable: true, writable: true });
    try {
      lift();
      move(310, 110);
      fireEvent.keyDown(window, { key: "Escape" });
      expect(ghost()).toBeNull();
      lift();
      expect(frames.size).toBe(1);
      flushFrames();
      expect(ghost()?.style.translate).toBe("300px 100px");
    } finally {
      Object.defineProperty(window, "cancelAnimationFrame", { value: cancelFrame, configurable: true, writable: true });
    }
  });

  it("writes no frame before the ghost has rendered", async () => {
    setup();
    const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    const wasAct = env.IS_REACT_ACT_ENVIRONMENT;
    env.IS_REACT_ACT_ENVIRONMENT = false;
    try {
      at("prompt-option-foo").dispatchEvent(
        new PointerEvent("pointerdown", { bubbles: true, pointerId: 1, button: 0, clientX: 200, clientY: 400 }),
      );
      window.dispatchEvent(new PointerEvent("pointermove", { pointerId: 1, clientX: 300, clientY: 100 }));
      window.dispatchEvent(new PointerEvent("pointermove", { pointerId: 1, clientX: 310, clientY: 110 }));
      expect(ghost()).toBeNull();
      expect(frames.size).toBe(1);
      flushFrames();
      await waitFor(() => expect(ghost()).not.toBeNull());
    } finally {
      env.IS_REACT_ACT_ENVIRONMENT = wasAct;
    }
  });

  it("puts a drag in flight back and drops its frame on unmount", () => {
    const unmount = setup();
    const option = at("prompt-option-foo");
    lift();
    move(310, 110);
    expect(frames.size).toBe(1);
    unmount();
    expect(frames.size).toBe(0);
    expect(root).not.toHaveAttribute("data-dragging");
    expect(option).not.toHaveAttribute("data-drag-source");
  });

  it("removes every listener it added, in the phase it added it", () => {
    const added = vi.spyOn(window, "addEventListener");
    const removed = vi.spyOn(window, "removeEventListener");
    const { unmount } = render(<OptionDrag />);
    const adds = added.mock.calls.map(([type, listener, options]) => [type, listener, options === true]);
    unmount();
    const removes = removed.mock.calls.map(([type, listener, options]) => [type, listener, options === true]);
    expect(adds.map(([type]) => type)).toEqual([
      "pointerdown",
      "pointermove",
      "pointerup",
      "pointercancel",
      "click",
      "dragstart",
      "keydown",
      "contextmenu",
      "blur",
    ]);
    expect(removes).toEqual(adds);
  });
});

describe("R9598000 the option ghost's language", () => {
  it("R9598000 R1301 the ghost marks a flagged card's name zh-CN and leaves the words round it to the reader's language", () => {
    render(
      <>
        <div data-testid="prompt-modal">
          <button type="button" data-testid="prompt-option-a" data-flagged-name="战士">
            <span lang="zh-CN">战士</span> — Enemy lane 2
          </button>
          <button type="button" data-testid="prompt-option-b">
            Warrior — Enemy lane 2
          </button>
        </div>
        <OptionDrag />
      </>,
    );
    const marked = (option: string): (string | null)[][] => {
      fireEvent.pointerDown(screen.getByTestId(option), { pointerId: 1, button: 0, clientX: 200, clientY: 400 });
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 300, clientY: 100 });
      const ghost = screen.getByTestId("drag-option-ghost");
      const parts = [...ghost.querySelectorAll("[lang]")].map((part) => [part.getAttribute("lang"), part.textContent]);
      expect(ghost.textContent).toMatch(/ — Enemy lane 2$/);
      fireEvent.pointerCancel(window, { pointerId: 1 });
      return parts;
    };
    expect(marked("prompt-option-a")).toEqual([["zh-CN", "战士"]]);
    expect(marked("prompt-option-b")).toEqual([]);
  });
});
