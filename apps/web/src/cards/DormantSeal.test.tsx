// R1839000 (#2435): a Dormant card's seal and its `data-dormant`, rendered on their own (DormantSeal.tsx): two
// ribbons crossing over the portrait, each drawn as a dark edge, a band and a light core, with a dashed line of
// runes along each. dormant.test.tsx holds the seal on a board's card (the veil, the rail over it, the motion
// gate).

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { DormantSeal, dormantAttr } from "./DormantSeal.tsx";

/** The two ribbons' lines, crossing at (50, 36). */
const RIBBONS = ["M-6 14 L106 58", "M-6 58 L106 14"];

afterEach(cleanup);

describe("R1839000 a Dormant card's seal", () => {
  it("R1839000 data-dormant is \"true\" with no countdown, else the turns left, and absent on a card that is not Dormant", () => {
    expect(dormantAttr({ turns: null })).toBe("true");
    expect(dormantAttr({ turns: 2 })).toBe("2");
    expect(dormantAttr({ turns: 0 })).toBe("0");
    expect(dormantAttr(null)).toBeUndefined();
  });

  it("R1839000 the ribbons cross the portrait, each a dark edge, a band and a light core, the runes dashed along them", () => {
    const { container } = render(<DormantSeal />);
    const ribbons = [...container.querySelectorAll(".cf-dormant-ribbons g")];
    expect(ribbons.map((ribbon) => [...ribbon.querySelectorAll("path")].map((path) => path.getAttribute("d")))).toEqual(
      RIBBONS.map((d) => [d, d, d]),
    );
    for (const ribbon of ribbons) {
      const strokes = [...ribbon.querySelectorAll("path")].map((path) => [path.getAttribute("stroke"), path.getAttribute("stroke-width")]);
      expect(strokes).toEqual([
        ["#0b0d12", "14"],
        ["#261b5c", "11"],
        ["#8a7bd8", "7"],
      ]);
    }
    const runes = [...container.querySelectorAll(".cf-dormant-runes path")];
    expect(runes.map((path) => path.getAttribute("d"))).toEqual(RIBBONS);
    for (const rune of runes) expect(rune.getAttribute("stroke-dasharray")).toBe("1.6 6");
  });
});
