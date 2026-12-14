// R711000: the practice setup's counts print in the reader's digits.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { AI_DIFFICULTY, DIFFICULTIES } from "@jackioh/engine/config";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { PracticeSetup } from "./PracticeSetup.tsx";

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
});
