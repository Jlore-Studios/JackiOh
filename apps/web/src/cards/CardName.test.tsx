// A past version's name in its plate (R9534000).

import { CATALOG } from "@jackioh/cards";
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { readSheet } from "../test/setup.ts";
import { CardName } from "./CardName.tsx";
import { faceModel } from "./model.ts";

const css = readSheet("src/cards/cards.css");
const PAST = "core-013@v0.6.7b";

function nameOf(defId: string): HTMLElement {
  const def = CATALOG["core-013"];
  if (def === undefined) throw new Error("no core-013");
  return render(<CardName face={faceModel({ defId, def: { ...def, id: defId }, radiant: false })} />).container;
}

describe("a past version's name in its plate", () => {
  it("R9534000 the version stands apart from the name, so a long name is cut before it", () => {
    const plate = nameOf(PAST);
    const name = CATALOG["core-013"]?.name ?? "";
    expect(plate.textContent).toBe(`${name} [v0.6.7b]`);
    expect(plate.querySelector(".card-name-own")?.textContent).toBe(name);
    expect(plate.querySelector(".card-name-version")?.textContent).toBe("[v0.6.7b]");
    // Only the name's own box gives way once the plate is clamped.
    expect(css).toMatch(/\.card-name\[data-clamped="true"\] \.card-name-own \{\s*flex: 0 1 auto;/);
    expect(css).not.toMatch(/\[data-clamped="true"\] \.card-name-version/);
  });

  it("R9534000 a current card's name is its name alone", () => {
    const plate = nameOf("core-013");
    expect(plate.querySelector(".card-name-stack")).toBeNull();
    expect(plate.textContent).toBe(CATALOG["core-013"]?.name);
  });
});
