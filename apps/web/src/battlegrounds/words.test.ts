// The one helper behind every Battlegrounds place reading.

import { afterEach, describe, expect, it } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { placeOfWords, placeWords } from "./words.ts";

afterEach(() => {
  resetLocaleForTests();
});

describe("placeWords", () => {
  it("placeWords says a lone place in English and Chinese", async () => {
    expect(placeWords(3)).toBe("Place 3");
    await setLocale("zh-CN");
    expect(placeWords(3)).toBe("第3名");
  });

  it("placeOfWords says a place of a count in English and Chinese", async () => {
    expect(placeOfWords(3, 8)).toBe("Place 3 of 8");
    await setLocale("zh-CN");
    expect(placeOfWords(3, 8)).toBe("第3名，共8名");
  });
});
