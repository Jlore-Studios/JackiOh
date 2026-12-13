import { describe, expect, it, vi } from "vitest";

import { dateBound, when } from "./section";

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
    expect(dateBound("2026-11-01T02:00")).toEqual({ ms: Date.parse("2026-11-01T02:00") });
    expect(dateBound(" 2026-11-01T02:00 ")).toEqual({ ms: Date.parse("2026-11-01T02:00") });
  });

  it("is invalid for text that is not a date", () => {
    expect(dateBound("garbage")).toBe("invalid");
    expect(dateBound("2026-13-45T99:99")).toBe("invalid");
  });
});
