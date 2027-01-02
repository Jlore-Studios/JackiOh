// The one helper behind every Battlegrounds bare-gold reading.

import { afterEach, describe, expect, it } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { goldWords, powerPriceWords } from "./gold.ts";

afterEach(() => {
  resetLocaleForTests();
});

describe("goldWords", () => {
  it("goldWords says the purse price in English and Chinese", async () => {
    expect(goldWords(3)).toBe("3 gold");
    await setLocale("zh-CN");
    expect(goldWords(3)).toBe("3金币");
  });
});

describe("powerPriceWords", () => {
  it("powerPriceWords says Passive for no price and the gold for any other, 0 included", async () => {
    expect([powerPriceWords(undefined), powerPriceWords(0), powerPriceWords(3)]).toEqual(["Passive", "0 gold", "3 gold"]);
    await setLocale("zh-CN");
    expect([powerPriceWords(undefined), powerPriceWords(3)]).toEqual(["被动", "3金币"]);
  });
});
