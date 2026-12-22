import { describe, expect, it, vi } from "vitest";

import { dateBound, usableNumber, when } from "./section";

describe("when", () => {
  it("stamps an instant in UTC, the same in every timezone", () => {
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
    vi.stubEnv("TZ", "America/New_York");
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
    vi.stubEnv("TZ", "Pacific/Kiritimati");
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
  });
});

describe("dateBound", () => {
  it("is no bound for an empty or blank field", () => {
    expect(dateBound("")).toEqual({ ms: undefined });
    expect(dateBound("   ")).toEqual({ ms: undefined });
  });

  it("is the epoch ms of a date", () => {
    expect(dateBound("2026-11-01T02:00")).toEqual({ ms: Date.UTC(2026, 10, 1, 2) });
    expect(dateBound(" 2026-11-01T02:00 ")).toEqual({ ms: Date.UTC(2026, 10, 1, 2) });
  });

  it("#8777 dateBound reads a time with no zone as UTC in every time zone", () => {
    vi.stubEnv("TZ", "America/New_York");
    // The stub took: a zoneless parse is now local, not UTC.
    expect(Date.parse("2026-11-01T02:00")).not.toBe(Date.UTC(2026, 10, 1, 2));
    expect(dateBound("2026-11-01T02:00")).toEqual({ ms: Date.UTC(2026, 10, 1, 2) });
  });

  it("is invalid for text that is not a date", () => {
    expect(dateBound("garbage")).toBe("invalid");
    expect(dateBound("2026-13-45T99:99")).toBe("invalid");
  });
});

describe("usableNumber", () => {
  it("is no value for an empty, blank, or non-numeric field", () => {
    expect(usableNumber("")).toBeUndefined();
    expect(usableNumber("   ")).toBeUndefined();
    expect(usableNumber("garbage")).toBeUndefined();
  });

  it("is the typed number, even when the server would refuse it", () => {
    expect(usableNumber("250")).toBe(250);
    expect(usableNumber(" 1650.5 ")).toBe(1650.5);
    expect(usableNumber("0")).toBe(0);
    expect(usableNumber("99999")).toBe(99999);
  });
});
