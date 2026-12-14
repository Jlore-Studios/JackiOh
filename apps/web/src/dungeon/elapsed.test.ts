// #6958: the dungeon run's elapsed-time clock reads in the reader's digits.

import { describe, expect, it } from "vitest";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { formatElapsedTime } from "./elapsed.ts";

describe("formatElapsedTime", () => {
  it("reads M:SS below the hour and H:MM:SS past it, never below zero", () => {
    expect(formatElapsedTime(0)).toBe("0:00");
    expect(formatElapsedTime(65_000)).toBe("1:05");
    expect(formatElapsedTime(65_999)).toBe("1:05");
    expect(formatElapsedTime(3_725_000)).toBe("1:02:05");
    expect(formatElapsedTime(-5000)).toBe("0:00");
  });

  it("#6958 formatElapsedTime reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(formatElapsedTime(65_000)).toBe(`${arabicDigits(1)}:${arabicDigits("05")}`);
      expect(formatElapsedTime(3_725_000)).toBe(`${arabicDigits(1)}:${arabicDigits("02")}:${arabicDigits("05")}`);
    } finally {
      restore();
    }
  });
});
