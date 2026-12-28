// A mark's words open without pressing it.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../../cards/inspect/constants.ts";
import { bgTestid } from "../testids.ts";
import { useNote } from "./Note.tsx";

const pressed = vi.fn();

function Mark({ reads = false }: { reads?: boolean }) {
  const { ref, handlers, read, draw } = useNote<HTMLButtonElement>();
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
