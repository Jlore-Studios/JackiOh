// #7065: the hero portrait's health and armor badges read in the reader's digits; their `data-*` stay raw.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { HeroPortrait } from "./Portrait.tsx";

afterEach(() => {
  cleanup();
});

describe("#7065 the hero portrait's badges", () => {
  it("#7065 shows health and armor in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const { container } = render(<HeroPortrait portrait="vanilla" health={14} armor={2} />);
      const health = container.querySelector(".hero-health");
      const armor = container.querySelector(".hero-armor");
      expect(health?.textContent).toBe(arabicDigits(14));
      expect(armor?.textContent).toBe(arabicDigits(2));
      expect(health).toHaveAttribute("data-health", "14");
      expect(armor).toHaveAttribute("data-armor", "2");
    } finally {
      restore();
    }
  });

  it("#7065 keeps the health badge clamped to zero", () => {
    const { container } = render(<HeroPortrait portrait="vanilla" health={-6} armor={0} />);
    expect(container.querySelector(".hero-health")?.textContent).toBe("0");
    expect(container.querySelector(".hero-health")).toHaveAttribute("data-health", "-6");
    expect(container.querySelector(".hero-armor")).toBeNull();
  });
});
