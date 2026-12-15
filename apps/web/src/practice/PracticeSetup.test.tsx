// R711000: the practice setup's counts print in the reader's digits. R7326001: its Start game stands in the screen's dock.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AI_DIFFICULTY, DECK_SIZE, DIFFICULTIES } from "@jackioh/engine/config";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { PracticeSetup } from "./PracticeSetup.tsx";
import { practiceTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("R711000 the practice setup's counts", () => {
  it("R711000 the tier card counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const difficulty = DIFFICULTIES[0];
      if (difficulty === undefined) throw new Error("no practice difficulty");
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={() => undefined}
        />,
      );
      const sizes = new Set(DIFFICULTIES.map((d) => AI_DIFFICULTY[d].deckSize));
      expect(sizes.size).toBeGreaterThan(0);
      for (const size of sizes) {
        expect(screen.getAllByText(`${arabicDigits(size)} cards`).length).toBeGreaterThan(0);
      }
    } finally {
      restore();
    }
  });

  it("R711000 the random deck's line names the engine's DECK_SIZE", () => {
    const restore = writeArabicDigits();
    try {
      const difficulty = DIFFICULTIES[0];
      if (difficulty === undefined) throw new Error("no practice difficulty");
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={() => undefined}
        />,
      );
      // In the reader's digits: a restated "25-card" would print Latin digits here and fail.
      expect(screen.getByTestId(practiceTestid.deckPreview)).toHaveTextContent(
        `A fresh ${arabicDigits(DECK_SIZE)}-card deck every game`,
      );
    } finally {
      restore();
    }
  });
});

describe("R7326001 Start game's dock", () => {
  it("R7326001 with no dock Start game ends the form; given the screen's dock it stands there and still submits the form", () => {
    const difficulty = DIFFICULTIES[0];
    if (difficulty === undefined) throw new Error("no practice difficulty");
    const setup = (dock: HTMLElement | null, onStart: () => void): ReturnType<typeof render> =>
      render(
        <PracticeSetup
          saved={{ kind: "none" }}
          initial={{ difficulty, deck: "random" }}
          defs={null}
          defsFailed
          onStart={onStart}
          dock={dock}
        />,
      );

    setup(null, () => undefined);
    expect(screen.getByTestId(practiceTestid.setup)).toContainElement(screen.getByTestId(practiceTestid.start));
    cleanup();

    const dock = document.createElement("div");
    document.body.append(dock);
    const onStart = vi.fn();
    setup(dock, onStart);
    const start = screen.getByTestId(practiceTestid.start) as HTMLButtonElement;
    expect(dock).toContainElement(start);
    expect(screen.getByTestId(practiceTestid.setup)).not.toContainElement(start);
    expect(start.type).toBe("submit");
    expect(start.form).toBe(screen.getByTestId(practiceTestid.setup));
    fireEvent.submit(screen.getByTestId(practiceTestid.setup));
    expect(onStart).toHaveBeenCalledWith(expect.objectContaining({ difficulty, deck: { kind: "random" } }));
    dock.remove();
  });
});
