import { describe, expect, it, vi } from "vitest";

import { when } from "./section";

describe("when", () => {
  it("stamps an instant in UTC, the same in every timezone", () => {
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
    vi.stubEnv("TZ", "America/New_York");
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
    vi.stubEnv("TZ", "Pacific/Kiritimati");
    expect(when(1761868800000)).toBe("10/31/2025, 12:00:00 AM");
  });
});
