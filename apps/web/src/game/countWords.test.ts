import { describe, expect, it } from "vitest";

import { inLanguage } from "../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { cardsWord, pileLabelWord } from "./countWords.ts";

describe("cardsWord (#7903)", () => {
  it("is singular for one and plural for the rest", () => {
    expect(cardsWord(1)).toBe("1 card");
    expect(cardsWord(0)).toBe("0 cards");
    expect(cardsWord(12)).toBe("12 cards");
  });

  it("leads with a dot when asked, in the same two shapes", () => {
    expect(cardsWord(1, { dot: true })).toBe("· 1 card");
    expect(cardsWord(0, { dot: true })).toBe("· 0 cards");
    expect(cardsWord(12, { dot: true })).toBe("· 12 cards");
    expect(cardsWord(1, { dot: false })).toBe("1 card");
  });

  it("reads in the reader's digits, both shapes", () => {
    const restore = writeArabicDigits();
    try {
      expect(cardsWord(1)).toBe(`${arabicDigits(1)} card`);
      expect(cardsWord(12)).toBe(`${arabicDigits(12)} cards`);
      expect(cardsWord(1, { dot: true })).toBe(`· ${arabicDigits(1)} card`);
      expect(cardsWord(12, { dot: true })).toBe(`· ${arabicDigits(12)} cards`);
    } finally {
      restore();
    }
  });
});

describe("pileLabelWord", () => {
  it("R9596000 lowers the pile's order by the reader's own letters", () => {
    expect(pileLabelWord("Your library", 2, "Order hidden")).toBe("Your library: 2 cards, order hidden. Show them");
    expect(inLanguage("tr", {}, () => pileLabelWord("Deste", 2, "Isı İle Sıralı"))).toBe("Deste: 2 cards, ısı ile sıralı. Show them");
  });
});
