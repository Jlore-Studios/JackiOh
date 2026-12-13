import { describe, expect, it } from "vitest";

import { clampBarCenter } from "./cardBar.ts";

describe("#7049 clampBarCenter keeps a card bar inside its range", () => {
  it("clampBarCenter keeps a centered bar where it is", () => {
    expect(clampBarCenter(195, 120, 0, 390)).toBe(195);
    // Exactly touching either end still fits.
    expect(clampBarCenter(60, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(330, 120, 0, 390)).toBe(330);
  });

  it("clampBarCenter pins the bar at the left and right edges", () => {
    expect(clampBarCenter(20, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(-40, 120, 0, 390)).toBe(60);
    expect(clampBarCenter(370, 120, 0, 390)).toBe(330);
    // A range that starts away from zero (a board container inside the page).
    expect(clampBarCenter(10, 100, 30, 330)).toBe(80);
    expect(clampBarCenter(400, 100, 30, 330)).toBe(280);
  });

  it("clampBarCenter centers the bar when it is wider than the range", () => {
    expect(clampBarCenter(10, 500, 0, 390)).toBe(195);
    expect(clampBarCenter(380, 500, 0, 390)).toBe(195);
    expect(clampBarCenter(50, 390, 0, 390)).toBe(195);
  });
});
