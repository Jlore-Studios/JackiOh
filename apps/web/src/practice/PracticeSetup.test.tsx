// R711000: the practice setup's counts print in the reader's digits.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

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
