// R711000: the deck builder's mana curve prints its counts in the reader's digits.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import ManaCurve from "./ManaCurve.tsx";
import { DECK_CURVE } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("R711000 the mana curve's counts", () => {
  it("R711000 the per-cost counts print in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      // core-001 costs 2 and core-019 costs 3, one card in each bucket.
      render(<ManaCurve cardIds={["core-001", "core-019"]} catalog={{ version: "v", cards: CATALOG }} />);
      const curve = screen.getByTestId(DECK_CURVE);
      expect(curve.getAttribute("aria-label")).toContain(`(2) Cost: ${arabicDigits(1)}`);
      expect(curve.getAttribute("aria-label")).toContain(`(3) Cost: ${arabicDigits(1)}`);
    } finally {
      restore();
    }
  });
});
