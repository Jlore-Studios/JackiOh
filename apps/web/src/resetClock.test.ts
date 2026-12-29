// R9987002: the menus' countdowns, against fixed clocks and the run crate's own week.

import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen } from "@testing-library/react";
import { createElement } from "react";

import { resetLocaleForTests, setLocale } from "./i18n/i18n.ts";
import { RESET_TAG_TESTID, ResetLine, ResetTag } from "./plaque/ResetTag.tsx";
import { RESET_REDRAW_MS, nextUtcDay, nextUtcWeek, timeLeftShort } from "./resetClock.ts";
import { arabicDigits, writeArabicDigits } from "./test/otherDigits.ts";
import { assaultWeekStart } from "./wasm/index.ts";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const DAYS_IN_A_WEEK = 7;
/** A Wednesday. */
const NOW = Date.UTC(2026, 11, 30, 15, 48);

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("R9987002 when a menu's day and week turn over", () => {
  it("R9987002 the day turns at the next UTC midnight, a whole day off at midnight itself", () => {
    expect(new Date(nextUtcDay(NOW)).toISOString()).toBe("2026-12-31T00:00:00.000Z");
    const midnight = Date.UTC(2026, 11, 31);
    expect(nextUtcDay(midnight)).toBe(midnight + DAY);
    expect(nextUtcDay(midnight - 1)).toBe(midnight);
  });

  it("R9987002 the week turns when the run crate's next week starts, whatever the day it is asked on", () => {
    for (let day = 0; day < 2 * DAYS_IN_A_WEEK; day += 1) {
      const now = NOW + day * DAY;
      const today = new Date(now).toISOString().slice(0, 10);
      const next = new Date(nextUtcWeek(now));
      expect(next.getTime()).toBe(Date.parse(`${assaultWeekStart(today)}T00:00:00Z`) + DAYS_IN_A_WEEK * DAY);
      expect(assaultWeekStart(next.toISOString().slice(0, 10))).toBe(next.toISOString().slice(0, 10));
    }
  });

  it("R9987002 a time left is its two largest units, rounded up to the minute and never nothing", () => {
    expect(timeLeftShort(6 * DAY + 8 * HOUR + 12 * MINUTE)).toBe("6d 8h");
    expect(timeLeftShort(DAY)).toBe("1d 0h");
    expect(timeLeftShort(DAY - MINUTE)).toBe("23h 59m");
    expect(timeLeftShort(8 * HOUR + 5 * MINUTE)).toBe("8h 05m");
    expect(timeLeftShort(8 * HOUR + 4 * MINUTE + 1)).toBe("8h 05m");
    expect(timeLeftShort(12 * MINUTE)).toBe("12m");
    expect(timeLeftShort(1)).toBe("1m");
    expect(timeLeftShort(0)).toBe("1m");
  });

  it("R711000 R9987002 a time left is in the reader's language, from Intl's own units", async () => {
    try {
      await setLocale("zh-CN");
      expect(timeLeftShort(6 * DAY + 8 * HOUR)).toBe("6天 8小时");
    } finally {
      resetLocaleForTests();
    }
  });

  it("R711000 R9987002 a time left prints in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      expect(timeLeftShort(8 * HOUR + 12 * MINUTE)).toBe(`${arabicDigits(8)}h ${arabicDigits(12)}m`);
    } finally {
      restore();
    }
  });

  it("R9987002 the tag and the line follow the clock, past the turn to the next one", () => {
    vi.useFakeTimers({ now: nextUtcDay(NOW) - 2 * MINUTE });
    render(createElement("p", null, createElement(ResetTag, { period: "day" }), createElement("b", null, createElement(ResetLine, { period: "week" }))));
    const tag = screen.getByTestId(RESET_TAG_TESTID);
    expect(tag).toHaveTextContent("Resets in 2m");
    // From Wednesday's last minutes to Monday.
    expect(screen.getByText("Resets in 4d 0h")).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(MINUTE);
    });
    expect(tag).toHaveTextContent("Resets in 1m");
    act(() => {
      vi.advanceTimersByTime(MINUTE + RESET_REDRAW_MS);
    });
    expect(tag).toHaveTextContent("Resets in 1d 0h");
  });
});
