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

  it("#7035 the bar counts read in the reader's digits while their data stays Latin", () => {
    const restore = writeArabicDigits();
    try {
      // Twelve copies of a 2-cost card: a two-digit drawn count.
      render(<ManaCurve cardIds={Array<string>(12).fill("core-001")} catalog={{ version: "v", cards: CATALOG }} />);
      const curve = screen.getByTestId(DECK_CURVE);
      const bar = curve.querySelector('[data-bucket="2"]');
      expect(bar?.getAttribute("data-count")).toBe("12");
      expect(bar?.querySelector(".db-bar-count")?.textContent).toBe(arabicDigits(12));
    } finally {
      restore();
    }
  });
});
