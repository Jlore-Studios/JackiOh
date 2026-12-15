// A prompt's options dragged as well as clicked (`./OptionDrag.tsx`, R658): a press past
// the threshold lifts the option, a release outside the panel clicks it. The drags are proved
// through the prompt suites; here the layer's idle mount is pinned.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { __resetSettingsForTests } from "../../settings/index.ts";
import OptionDrag from "./OptionDrag.tsx";

beforeEach(() => {
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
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
    const moved = screen.getByTestId("drag-option-ghost");
    expect(moved.style.translate).toBe("320px 120px");
    expect(moved.style.left).toBe("");
    expect(moved.style.top).toBe("");
  });
});
