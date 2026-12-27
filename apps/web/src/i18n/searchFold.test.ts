// Issue #5769: the one fold every card search reads a query and a card's words through (i18n/searchFold.ts).

import { describe, expect, it } from "vitest";

import { foldForSearch } from "./searchFold.ts";

describe("foldForSearch (#5769)", () => {
  it("#5769 maps every apostrophe mark to a straight one", () => {
    // U+2018, U+2019, U+02BC, U+2032, U+00B4 and the full-width U+FF07.
    for (const mark of ["\u2018", "\u2019", "\u02BC", "\u2032", "\u00B4", "\uFF07"]) {
      expect(foldForSearch(`Jlockeed${mark}s`), `U+${mark.codePointAt(0)?.toString(16)}`).toBe("jlockeed's");
    }
  });

  it("#5769 maps curly double quotes to a straight one", () => {
    expect(foldForSearch("\u201CHi\u201D")).toBe('"hi"');
  });

  it("#5769 strips accents, composed or decomposed, and lower-cases", () => {
    expect(foldForSearch("Monta\u00F1a")).toBe("montana");
    expect(foldForSearch("Montan\u0303a")).toBe("montana");
    expect(foldForSearch("\u0130stanbul")).toBe("istanbul");
    expect(foldForSearch("BRAMBLE")).toBe("bramble");
  });

  it("#5769 turns compatibility forms into plain ones", () => {
    expect(foldForSearch("\uFF2B\uFF39\uFF07\uFF53")).toBe("ky's");
    expect(foldForSearch("a\u00A0b")).toBe("a b");
    expect(foldForSearch("a\u3000b")).toBe("a b");
    expect(foldForSearch("\u2026")).toBe("...");
  });

  it("#5769 leaves hanzi and a stat term unchanged", () => {
    expect(foldForSearch("饕餮")).toBe("饕餮");
    expect(foldForSearch("3+/4-")).toBe("3+/4-");
    expect(foldForSearch("3/4")).toBe("3/4");
    // Full-width punctuation becomes ASCII, which is safe because the query and the text are both folded.
    expect(foldForSearch("你好\uFF0C世界")).toBe("你好,世界");
  });

  it("R9596000 a letter with no plain form of its own is found by the plain one, in either case", () => {
    expect(foldForSearch("Işık KILIÇ")).toBe(foldForSearch("isik kilic"));
    expect(foldForSearch("Đại địa")).toBe("dai dia");
  });

  it("#5769 folding twice changes nothing", () => {
    for (const text of ["Jlockeed\u2019s Forever War", "Monta\u00F1a Giant", "\u201CHi\u201D", "\uFF2B\uFF39\uFF07\uFF53", "饕餮 \u0130stanbul 3+/4-", "Đ ı"]) {
      expect(foldForSearch(foldForSearch(text))).toBe(foldForSearch(text));
    }
  });
});
