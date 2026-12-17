// pickRange: the choice dialog's pick count, "2" or "1–3", in the reader's digits (§10.6).

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { formatNumber, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { pickRange } from "./promptRange.ts";

describe("pickRange", () => {
  beforeEach(() => {
    resetLocaleForTests();
  });
  afterEach(() => {
    resetLocaleForTests();
  });

  it("pickRange writes one number when the bounds are equal", () => {
    expect(pickRange(2, 2)).toBe(formatNumber(2));
    expect(pickRange(2, 2)).toBe("2");
  });

  it("pickRange writes an en-dash range when they differ", () => {
    expect(pickRange(1, 3)).toBe("1–3");
    expect(pickRange(1, 3)).toBe(`${formatNumber(1)}\u2013${formatNumber(3)}`);
  });

  it("pickRange writes the reader's digits", async () => {
    await setLocale("zh-CN");
    expect(pickRange(2, 2)).toBe(formatNumber(2));
    expect(pickRange(1, 3)).toBe(`${formatNumber(1)}\u2013${formatNumber(3)}`);
  });
});
