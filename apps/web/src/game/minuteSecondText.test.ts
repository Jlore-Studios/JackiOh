// #8649: one shared `m:ss` countdown for the queue banner, the inbox challenge row and the stats
// loader. The helper prints it; each caller keeps its own millisecond rounding.

import { describe, expect, it } from "vitest";

import { challengeLeftText } from "../inbox/order.ts";
import { queueClock } from "../shell/QueueBanner.tsx";
import { clockOf } from "../stats/LoadProgress.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { minuteSecondText } from "./countWords.ts";

describe("minuteSecondText (#8649)", () => {
  it("prints whole seconds as minutes and two-digit seconds, never below zero", () => {
    expect(minuteSecondText(0)).toBe("0:00");
    expect(minuteSecondText(59)).toBe("0:59");
    expect(minuteSecondText(60)).toBe("1:00");
    expect(minuteSecondText(61)).toBe("1:01");
    expect(minuteSecondText(62 * 60 + 5)).toBe("62:05");
    expect(minuteSecondText(-5)).toBe("0:00");
  });

  it("reads in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(minuteSecondText(65)).toBe(`${arabicDigits(1)}:${arabicDigits("05")}`);
      expect(minuteSecondText(0)).toBe(`${arabicDigits(0)}:${arabicDigits("00")}`);
    } finally {
      restore();
    }
  });

  it("matches the queue, inbox and loader clocks at their shared boundaries", () => {
    for (const ms of [0, 59_000, 60_000, 61_000]) {
      const bare = minuteSecondText(ms / 1000);
      expect(queueClock(ms)).toBe(bare);
      expect(challengeLeftText(ms)).toBe(`${bare} left`);
      expect(clockOf(ms)).toBe(bare);
    }
    expect(queueClock(-1_000)).toBe("0:00");
    expect(challengeLeftText(-5_000)).toBe("0:00 left");
    expect(clockOf(-500)).toBe("0:00");
  });

  it("keeps each caller's rounding at its edge", () => {
    expect(queueClock(59_999)).toBe("0:59");
    expect(challengeLeftText(119_001)).toBe("2:00 left");
    expect(challengeLeftText(119_000)).toBe("1:59 left");
    expect(clockOf(59_499)).toBe("0:59");
    expect(clockOf(59_500)).toBe("1:00");
  });

  it("prints every moved clock as m:ss with each caller's rounding", () => {
    for (const whole of [0, 59, 65]) {
      expect(minuteSecondText(whole)).toBe(whole === 0 ? "0:00" : whole === 59 ? "0:59" : "1:05");
    }
    // Ceil sites (match, shop, watch, Duos round, prompt hook): 59.999 s reads the next minute.
    for (const ms of [59_999, 65_001]) {
      expect(minuteSecondText(Math.ceil(ms / 1000))).toBe(ms < 60_000 ? "1:00" : "1:06");
    }
    // Whole-second sites (series picker): exact values.
    expect(minuteSecondText(30)).toBe("0:30");
    expect(minuteSecondText(7)).toBe("0:07");
  });
});
