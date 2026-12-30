// The replay toolbar's faces are the game's own icons (#8998).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { replayTestid, ReplayToolbar } from "./ReplayToolbar.tsx";

afterEach(cleanup);

/** The seven buttons in their order, with the icon, name and shortcut of each while paused. */
const BUTTONS = [
  [replayTestid.start, "skipBack", "To the start", null],
  [replayTestid.backTurn, "turnBack", "Back a turn", "Shift+ArrowLeft"],
  [replayTestid.backStep, "stepBack", "Back a step", "ArrowLeft"],
  [replayTestid.play, "play", "Play", null],
  [replayTestid.forwardStep, "stepForward", "Forward a step", "ArrowRight"],
  [replayTestid.forwardTurn, "turnForward", "Forward a turn", "Shift+ArrowRight"],
  [replayTestid.end, "skipForward", "To the end", null],
] as const;

function toolbar(playing: boolean) {
  return <ReplayToolbar at={1} last={3} playing={playing} onPlaying={vi.fn()} onGoTo={vi.fn()} onTurn={vi.fn()} readout="2 of 4" />;
}

describe("#8998 the replay toolbar", () => {
  it("#8998 every replay button draws one Icon and no character", () => {
    const { rerender } = render(toolbar(false));
    expect(screen.getAllByRole("button").map((button) => button.getAttribute("data-testid"))).toEqual(BUTTONS.map(([id]) => id));
    const drawings = new Set<string>();
    for (const [id, name] of BUTTONS) {
      const button = screen.getByTestId(id);
      expect(button.textContent, id).toBe("");
      const icons = button.querySelectorAll("svg.icon");
      expect(icons, id).toHaveLength(1);
      // The icon class and its name only: no size of its own, so the seven are one size, and one stroke.
      expect(icons[0]?.getAttribute("class"), id).toBe(`icon icon--${name}`);
      expect(icons[0]?.getAttribute("stroke"), id).toBe("currentColor");
      expect(icons[0]?.getAttribute("stroke-width"), id).toBe("1.5");
      drawings.add(icons[0]?.innerHTML ?? "");
    }
    expect(drawings.size).toBe(BUTTONS.length);

    rerender(toolbar(true));
    const play = screen.getByTestId(replayTestid.play);
    expect(play.querySelector("svg")?.getAttribute("class")).toBe("icon icon--pause");
    expect(play.textContent).toBe("");
    expect(drawings).not.toContain(play.querySelector("svg")?.innerHTML);
  });

  it("#8998 every replay button keeps its name, tooltip and shortcut", () => {
    const { rerender } = render(toolbar(false));
    for (const [id, , label, keys] of BUTTONS) {
      const button = screen.getByTestId(id);
      expect(button.getAttribute("aria-label"), id).toBe(label);
      expect(button.getAttribute("title")?.startsWith(label), id).toBe(true);
      expect(button.getAttribute("aria-keyshortcuts"), id).toBe(keys);
    }
    rerender(toolbar(true));
    const play = screen.getByTestId(replayTestid.play);
    expect(play.getAttribute("aria-label")).toBe("Pause");
    expect(play.getAttribute("title")).toBe("Pause");
  });
});

describe("the held scrubber", () => {
  const held = (onScrub: (index: number | null) => void, readout: string) => (
    <ReplayToolbar at={1} last={3} playing={false} onPlaying={vi.fn()} onGoTo={vi.fn()} onTurn={vi.fn()} onScrub={onScrub} readout={readout} />
  );

  it("reports the end of a hold it is unmounted in", () => {
    const onScrub = vi.fn();
    const { unmount } = render(held(onScrub, "2 of 4"));
    fireEvent.pointerDown(screen.getByTestId(replayTestid.scrubber));
    expect(onScrub).toHaveBeenLastCalledWith(1);
    unmount();
    expect(onScrub).toHaveBeenLastCalledWith(null);
  });

  it("keeps the readout at least as wide as when the hold began, until it ends", () => {
    const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(120);
    try {
      const { rerender } = render(held(vi.fn(), "Step 2 of 4 · Turn 1"));
      const readout = screen.getByTestId(replayTestid.readout);
      expect(readout.style.minWidth).toBe("");
      fireEvent.pointerDown(screen.getByTestId(replayTestid.scrubber));
      rerender(held(vi.fn(), "Step 4 of 4"));
      expect(readout.style.minWidth).toBe("120px");
      fireEvent.pointerUp(window);
      expect(readout.style.minWidth).toBe("");
    } finally {
      width.mockRestore();
    }
  });
});
