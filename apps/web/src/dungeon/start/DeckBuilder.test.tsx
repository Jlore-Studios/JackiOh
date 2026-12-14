// R711000: the dungeon deck builder's counts print in the reader's digits.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { dungeonTestid } from "../testids.ts";
import { DeckBuilder } from "./DeckBuilder.tsx";

afterEach(() => {
  cleanup();
});

describe("R711000 the deck builder's counts", () => {
  it("R711000 the chosen count and the slot meter print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <DeckBuilder
          offered={[]}
          picked={["traininggrounds-001", "traininggrounds-002", "traininggrounds-003"]}
          onToggle={() => undefined}
          slots={[2, 0, 0, 0, 0, 0]}
          filled={[1, 0, 0, 0, 0, 0]}
          starterSize={10}
        />,
      );
      expect(screen.getByTestId(dungeonTestid.chosenCount)).toHaveTextContent(
        `Cards: ${arabicDigits(3)} of ${arabicDigits(10)}`,
      );
      expect(screen.getByTestId(dungeonTestid.slotsMeter)).toHaveTextContent(
        `Common ${arabicDigits(1)} of ${arabicDigits(2)}`,
      );
    } finally {
      restore();
    }
  });
});
