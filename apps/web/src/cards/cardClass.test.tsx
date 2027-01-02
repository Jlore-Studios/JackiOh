// R10929000: the class of a card, looked up by id, and each class's mark.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import classesJson from "../../../../crates/cards/classes.json";
import { CARD_CLASSES, classMarkSrc, classOf } from "./cardClass.ts";
import { ClassMark } from "./ClassMark.tsx";

afterEach(cleanup);

describe("R10929000 a card's class", () => {
  it("R10929000 a past version reads its card's class, and a token, fused or mode card has none", () => {
    expect(classOf("core-001")).toBe("Warlord");
    expect(classOf("core-001@v0.5.5")).toBe("Warlord");
    expect(classOf("core-002")).toBe("Neutral");
    for (const id of ["core-t-sheep", "fused:1", "puzzlebox-016", "stinkyscape-t-dormant-starship", "no-such-card", "constructor"]) {
      expect(classOf(id), id).toBeNull();
    }
  });

  it("R10929000 the class list is the data's", () => {
    expect([...new Set(Object.values(classesJson))].sort()).toEqual([...CARD_CLASSES].sort());
  });

  it("R10929000 each class has a mark of its own shape", () => {
    // The colors taken out, so two that differ by color alone are the same.
    const shapes = CARD_CLASSES.map((cardClass) => decodeURIComponent(classMarkSrc(cardClass)).replace(/#[0-9a-f]{6}/giu, ""));
    expect(new Set(shapes).size).toBe(CARD_CLASSES.length);
    for (const shape of shapes) expect(shape).toContain("<svg");
  });

  it("R10929000 a mark prints its class's name, and its glyph is decoration", () => {
    const { container } = render(<ClassMark cardClass="Cleric" />);
    expect(screen.getByText("Cleric")).toBeInTheDocument();
    expect(container.querySelector("img")).toHaveAttribute("alt", "");
  });
});
