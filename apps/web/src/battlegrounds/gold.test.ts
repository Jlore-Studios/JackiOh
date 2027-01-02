// The one helper behind every Battlegrounds bare-gold reading.

import { afterEach, describe, expect, it } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { goldWords } from "./gold.ts";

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
