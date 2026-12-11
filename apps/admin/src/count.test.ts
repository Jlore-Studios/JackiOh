import { describe, expect, it } from "vitest";
import { count, plural } from "./count";

describe("count", () => {
  it("groups a count above 999 by thousands", () => {
    expect(count(1000)).toBe("1,000");
    expect(count(1234567)).toBe("1,234,567");
  });

  it("leaves small counts readable", () => {
    expect(count(0)).toBe("0");
    expect(count(7)).toBe("7");
    expect(count(999)).toBe("999");
  });

  it("does not round a fraction", () => {
    expect(count(9.1)).toBe("9.1");
    expect(count(0.34)).toBe("0.34");
    expect(count(0.3456)).toBe("0.3456");
    expect(count(12345.5)).toBe("12,345.5");
  });

  it("keeps a negative sign", () => {
    expect(count(-1234)).toBe("-1,234");
  });
});

describe("plural", () => {
  it("uses the singular only for one", () => {
    expect(plural(1, "day", "days")).toBe("day");
    expect(plural(0, "day", "days")).toBe("days");
    expect(plural(2, "day", "days")).toBe("days");
    expect(plural(0, "commit", "commits")).toBe("commits");
    expect(plural(7, "row", "rows")).toBe("rows");
  });

  it("reads with its grouped count", () => {
    expect(`${count(1)} ${plural(1, "day", "days")}`).toBe("1 day");
    expect(`${count(12345)} ${plural(12345, "commit", "commits")}`).toBe("12,345 commits");
  });
});
