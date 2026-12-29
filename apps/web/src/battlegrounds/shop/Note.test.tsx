// A mark's words open without pressing it.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../../cards/inspect/constants.ts";
import { NOTE_GAP_PX } from "../config.ts";
import { bgTestid } from "../testids.ts";
import { useNote } from "./Note.tsx";

const pressed = vi.fn();

function Mark({ reads = false, beside = false }: { reads?: boolean; beside?: boolean }) {
  const { ref, handlers, read, draw } = useNote<HTMLButtonElement>({ beside });
  return (
    <>
      <button type="button" ref={ref} {...handlers} onClick={reads ? read : pressed}>
        mark
      </button>
      {draw(<span>what it means</span>)}
    </>
  );
}

const pass = (ms: number): void => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};
const shown = (): boolean => screen.queryByTestId(bgTestid.note) !== null;

beforeEach(() => {
  vi.useFakeTimers();
  pressed.mockClear();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("R9950000 a mark's note", () => {
  it("R9950000 a finger's hold reads it and presses nothing, and a tap presses it", () => {
    render(<Mark />);
    const mark = screen.getByRole("button");
    const touch = { pointerType: "touch", pointerId: 1, clientX: 5, clientY: 5 };
    fireEvent.pointerDown(mark, touch);
    pass(LONG_PRESS_MS);
    expect(shown()).toBe(true);
    fireEvent.pointerUp(mark, touch);
    fireEvent.click(mark);
    expect(pressed).not.toHaveBeenCalled();
    pass(5000);
    fireEvent.pointerDown(mark, touch);
    fireEvent.pointerUp(mark, touch);
    fireEvent.click(mark);
    expect(pressed).toHaveBeenCalledTimes(1);
  });

  it("R9950000 a mouse's rest reads it, and leaving puts it away", () => {
    render(<Mark />);
    const mark = screen.getByRole("button");
    fireEvent.pointerEnter(mark, { pointerType: "mouse" });
    pass(HOVER_DELAY_MS);
    expect(shown()).toBe(true);
    fireEvent.pointerLeave(mark, { pointerType: "mouse" });
    expect(shown()).toBe(false);
  });

  it("R9950000 a mark that does nothing else opens it by a tap", () => {
    render(<Mark reads />);
    fireEvent.click(screen.getByRole("button"));
    expect(shown()).toBe(true);
  });
});

describe("#10108 a note takes its place from bubblePlacement without the height cap", () => {
  const openAt = (top: number, beside: boolean): CSSStyleDeclaration => {
    render(<Mark reads beside={beside} />);
    const mark = screen.getByRole("button");
    vi.spyOn(mark, "getBoundingClientRect").mockReturnValue(new DOMRect(10, top, 40, 40));
    fireEvent.click(mark);
    return screen.getByTestId(bgTestid.note).style;
  };

  it("#10108 beside its mark on a phone held sideways it sits level with the mark, uncapped", () => {
    vi.stubGlobal("innerWidth", 844);
    vi.stubGlobal("innerHeight", 390);
    const upper = openAt(100, true);
    expect(upper.left).toBe(`${50 + NOTE_GAP_PX}px`);
    expect(upper.top).toBe("100px");
    expect(upper.bottom).toBe("");
    expect(upper.maxHeight).toBe("");
    cleanup();

    const lower = openAt(300, true);
    expect(lower.left).toBe(`${50 + NOTE_GAP_PX}px`);
    expect(lower.top).toBe("");
    expect(lower.bottom).toBe("50px");
    expect(lower.maxHeight).toBe("");
  });

  it("#10108 under or over its mark it is uncapped too, since it cannot scroll", () => {
    vi.stubGlobal("innerWidth", 390);
    vi.stubGlobal("innerHeight", 844);
    const under = openAt(100, true);
    expect(under.top).toBe("146px");
    expect(under.maxHeight).toBe("");
    cleanup();

    const over = openAt(700, false);
    expect(over.bottom).toBe("150px");
    expect(over.maxHeight).toBe("");
  });
});
