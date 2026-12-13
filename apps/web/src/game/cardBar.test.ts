import { BOARD_MOVED_EVENT } from "../fx/anchors.ts";
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { clampBarCenter, useBoxes } from "./cardBar.ts";

describe("#7049 clampBarCenter keeps a card bar inside its range", () => {
  it("clampBarCenter keeps a centered bar where it is", () => {
    expect(clampBarCenter(195, 120, 0, 390)).toBe(195);
    // Exactly touching either end still fits.
    expect(clampBarCenter(60, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(330, 120, 0, 390)).toBe(330);
  });

  it("clampBarCenter pins the bar at the left and right edges", () => {
    expect(clampBarCenter(20, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(-40, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(370, 120, 0, 390)).toBe(330);
    // A range that starts away from zero (a board container inside the page).
    expect(clampBarCenter(10, 100, 30, 330)).toBe(80);
    expect(clampBarCenter(400, 100, 30, 330)).toBe(280);
  });

  it("clampBarCenter centers the bar when it is wider than the range", () => {
    expect(clampBarCenter(10, 500, 0, 390)).toBe(195);
    expect(clampBarCenter(380, 500, 0, 390)).toBe(195);
    expect(clampBarCenter(50, 390, 0, 390)).toBe(195);
  });
});

describe("#7075 useBoxes measures on events, not every frame", () => {
  const shift = { x: 0 };
  let host: HTMLElement;

  function setup(origin: "host" | "viewport" = "viewport") {
    host = document.createElement("div");
    host.innerHTML = '<div data-testid="a"></div>';
    document.body.append(host);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const left = this.getAttribute("data-testid") === "a" ? 10 + shift.x : 0;
      return { left, top: 5, width: 20, height: 30, right: left + 20, bottom: 35, x: left, y: 5, toJSON: () => ({}) };
    });
    return renderHook(() => useBoxes(host, "a", origin));
  }

  afterEach(() => {
    cleanup();
    host.remove();
    shift.x = 0;
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("useBoxes schedules no animation frame while idle", async () => {
    const frames = vi.spyOn(window, "requestAnimationFrame");
    const { result } = setup();
    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.get("a")).toEqual({ left: 10, top: 5, width: 20, height: 30 });
    expect(frames).not.toHaveBeenCalled();
  });

  it("useBoxes re-measures on resize, orientationchange and a capture-phase scroll", () => {
    const { result } = setup();
    const triggers: [string, () => void][] = [
      ["resize", () => window.dispatchEvent(new Event("resize"))],
      ["orientationchange", () => window.dispatchEvent(new Event("orientationchange"))],
      ["scroll", () => host.dispatchEvent(new Event("scroll"))],
      ["transitionend", () => host.firstElementChild?.dispatchEvent(new Event("transitionend", { bubbles: true }))],
      ["animationend", () => host.firstElementChild?.dispatchEvent(new Event("animationend", { bubbles: true }))],
    ];
    for (const [index, [name, fire]] of triggers.entries()) {
      shift.x = index + 1;
      act(fire);
      expect(result.current.get("a")?.left, name).toBe(10 + shift.x);
    }
  });

  it("useBoxes re-measures when the host is resized", () => {
    const callbacks: ResizeObserverCallback[] = [];
    class StubResizeObserver {
      constructor(callback: ResizeObserverCallback) {
        callbacks.push(callback);
      }
      observe(): void {}
      disconnect(): void {}
    }
    vi.stubGlobal("ResizeObserver", StubResizeObserver);
    const { result } = setup();
    shift.x = 4;
    act(() => {
      for (const callback of callbacks) callback([], {} as ResizeObserver);
    });
    expect(result.current.get("a")?.left).toBe(14);
  });

  it("useBoxes re-measures after a commit that moved the zone, and keeps its state when nothing moved", () => {
    const { result, rerender } = setup();
    const before = result.current;
    rerender();
    expect(result.current).toBe(before);
    shift.x = 9;
    rerender();
    expect(result.current.get("a")?.left).toBe(19);
  });

  it("useBoxes measures from the host's corner when asked", () => {
    // The mocked host stands at (0, 5), so the zone's top is 0 from it.
    const { result } = setup("host");
    expect(result.current.get("a")).toEqual({ left: 10, top: 0, width: 20, height: 30 });
  });

  it("useBoxes follows a finite running animation frame by frame and stops with it", async () => {
    let running = false;
    const getAnimations = vi.fn(() =>
      running
        ? [
            {
              playState: "running",
              effect: { target: host.firstElementChild, getComputedTiming: () => ({ endTime: 200 }) },
            },
          ]
        : [],
    );
    Object.defineProperty(document, "getAnimations", { configurable: true, value: getAnimations });
    const { result } = setup();
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => frames.push(callback));
    expect(frames).toHaveLength(0);
    running = true;
    act(() => host.firstElementChild?.dispatchEvent(new Event("transitionrun", { bubbles: true })));
    expect(frames).toHaveLength(1);
    shift.x = 6;
    act(() => frames.shift()?.(0));
    expect(result.current.get("a")?.left).toBe(16);
    expect(frames).toHaveLength(1);
    running = false;
    shift.x = 8;
    act(() => frames.shift()?.(0));
    expect(result.current.get("a")?.left).toBe(18);
    expect(frames).toHaveLength(0);
    Reflect.deleteProperty(document, "getAnimations");
  });

  it("useBoxes follows an animation that was already running when it mounted", () => {
    const getAnimations = vi.fn(() => [
      { playState: "running", effect: { target: host.firstElementChild, getComputedTiming: () => ({ endTime: 250 }) } },
    ]);
    Object.defineProperty(document, "getAnimations", { configurable: true, value: getAnimations });
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => frames.push(callback));
    const { result } = setup();
    expect(frames).toHaveLength(1);
    shift.x = 5;
    act(() => frames.shift()?.(0));
    expect(result.current.get("a")?.left).toBe(15);
    Reflect.deleteProperty(document, "getAnimations");
  });

  it("useBoxes re-measures when the fx layer's shake moves the board", () => {
    const { result } = setup();
    shift.x = 7;
    act(() => {
      window.dispatchEvent(new Event(BOARD_MOVED_EVENT));
    });
    expect(result.current.get("a")?.left).toBe(17);
  });
});
