import { describe, expect, it } from "vitest";

import { inLanguage, resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import zhCN from "../i18n/zh-CN.json";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { budgetWord, cardsWord, pileLabelWord, powerRoundsLeftWord, turnEndsWord } from "./countWords.ts";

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

describe("turnEndsWord", () => {
  it("names the side whose turn runs out, in English", () => {
    expect(turnEndsWord("you", 1)).toBe("Your turn ends in 1 second");
    expect(turnEndsWord("you", 2)).toBe("Your turn ends in 2 seconds");
    expect(turnEndsWord("opponent", 1)).toBe("Opponent's turn ends in 1 second");
    expect(turnEndsWord("opponent", 29)).toBe("Opponent's turn ends in 29 seconds");
  });

  it("reads in the reader's language at call time", () => {
    expect(inLanguage("zh-CN", zhCN, () => turnEndsWord("opponent", 29))).toBe("对手的回合还剩29秒");
    expect(inLanguage("zh-CN", zhCN, () => turnEndsWord("opponent", 1))).toBe("对手的回合还剩1秒");
    expect(inLanguage("zh-CN", zhCN, () => turnEndsWord("you", 2))).toBe("你的回合还剩2秒");
  });
});

describe("budgetWord", () => {
  it("reads 0/1/at-limit/over-budget byte-identical", () => {
    expect(budgetWord(0, 5)).toBe("(0) of (5) spent");
    expect(budgetWord(1, 5)).toBe("(1) of (5) spent");
    expect(budgetWord(5, 5)).toBe("(5) of (5) spent");
    expect(budgetWord(6, 5)).toBe("(6) of (5) spent");
  });

  it("reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(budgetWord(0, 5)).toBe(`(${arabicDigits(0)}) of (${arabicDigits(5)}) spent`);
      expect(budgetWord(1, 5)).toBe(`(${arabicDigits(1)}) of (${arabicDigits(5)}) spent`);
      expect(budgetWord(6, 5)).toBe(`(${arabicDigits(6)}) of (${arabicDigits(5)}) spent`);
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

  it("#10604 German nouns keep their capital inside a sentence", () => {
    expect(inLanguage("de", {}, () => pileLabelWord("Dein Deck", 2, "Reihenfolge verdeckt"))).toBe("Dein Deck: 2 cards, Reihenfolge verdeckt. Show them");
  });

  it("R9596000 is English whole where the pile's order or the sentence around it has no words", () => {
    const parts = { "Your deck": "Tu mazo", "Order hidden": "Orden oculto" };
    const outer = {
      "{title}: {count} card, {order}. Show them": "{title}: {count} carta, {order}. Mostrarla",
      "{title}: {count} cards, {order}. Show them": "{title}: {count} cartas, {order}. Mostrarlas",
    };
    const label = (count: number) => (): string => pileLabelWord(t("Your deck"), count, t("Order hidden"));
    expect(inLanguage("es", { ...parts, ...outer }, label(2))).toBe("Tu mazo: 2 cartas, orden oculto. Mostrarlas");
    expect(inLanguage("es", { ...parts, ...outer }, label(1))).toBe("Tu mazo: 1 carta, orden oculto. Mostrarla");
    expect(inLanguage("es", { "Your deck": "Tu mazo", ...outer }, label(2)), "no words for the order").toBe("Your deck: 2 cards, order hidden. Show them");
    expect(inLanguage("es", parts, label(2)), "no words for the sentence").toBe("Your deck: 2 cards, order hidden. Show them");
  });
});

describe("powerRoundsLeftWord", () => {
  it("powerRoundsLeftWord says next round for one and counts the rest", async () => {
    expect([powerRoundsLeftWord(1), powerRoundsLeftWord(2)]).toEqual(["Usable again next round", "Usable again in 2 rounds"]);
    const restore = writeArabicDigits();
    try {
      expect(powerRoundsLeftWord(2)).toBe(`Usable again in ${arabicDigits(2)} rounds`);
    } finally {
      restore();
    }
    try {
      await setLocale("zh-CN");
      expect([powerRoundsLeftWord(1), powerRoundsLeftWord(2)]).toEqual([
        zhCN["Usable again next round"],
        zhCN["Usable again in {count} rounds"].replace("{count}", "2"),
      ]);
    } finally {
      resetLocaleForTests();
    }
  });
});
