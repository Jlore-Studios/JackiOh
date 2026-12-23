// #8360: the Daily puzzle's UTC days.

import { describe, expect, it } from "vitest";

import { dayBefore, endOfDay, realDay, utcDay } from "./days.ts";

describe("#8360 the Daily puzzle's days", () => {
  it("#8360 steps back over a month and a year, and ends a day at the next midnight UTC", () => {
    expect(dayBefore("2026-03-01", 1)).toBe("2026-02-28");
    expect(dayBefore("2027-01-02", 7)).toBe("2026-12-26");
    expect(endOfDay("2026-12-23")).toBe(Date.UTC(2026, 11, 24));
    expect(utcDay(endOfDay("2026-12-23") - 1)).toBe("2026-12-23");
  });

  it("#8360 an address names a real day or none", () => {
    expect(realDay("2026-12-23")).toBe("2026-12-23");
    for (const raw of [null, "", "today", "2026-02-31", "2026-13-01", "2026-1-1", "2026-12-23T00:00"]) expect(realDay(raw), String(raw)).toBeNull();
  });
});
