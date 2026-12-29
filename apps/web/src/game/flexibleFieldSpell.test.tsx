// R10014000: a Field Spell with Flexible lies on a unit zone. It is no Unit there, so its face draws no Attack
// or Health; the same card Animated is a Unit and draws both. The face model decides, off the view.

import { CATALOG } from "@jackioh/cards";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { baseView, emptySide, unit } from "../test/fixtures.ts";
import Board from "./Board.tsx";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";

afterEach(cleanup);

/** Goo Puddle, a Field Spell with Flexible. */
const GOO_PUDDLE = "vainglorious-151-1";

describe("R10014000 a Field Spell lying on a unit zone", () => {
  it("R10014000 draws no Attack or Health, and a Unit beside it and an Animated one do", () => {
    const flat = { defId: GOO_PUDDLE, attack: 0, health: 0, maxHealth: 0, canAct: false };
    const view = baseView({
      you: emptySide("p1", {
        units: [
          unit("p1", { instanceId: "goo", ...flat }),
          unit("p1", { instanceId: "minion" }),
          unit("p1", { instanceId: "woken", ...flat, attack: 2, health: 2, maxHealth: 2, animated: {} }),
          null,
          null,
        ],
      }),
    });
    render(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <Board view={view} />
      </CatalogContext.Provider>,
    );
    const attackOf = (id: string): Element | null => screen.getByTestId(`card-${id}`).querySelector("[data-attack]");
    expect(CATALOG[GOO_PUDDLE]?.type).toBe("Field Spell");
    expect(attackOf("goo")).toBeNull();
    expect(attackOf("minion")).not.toBeNull();
    expect(attackOf("woken")).toHaveAttribute("data-attack", "2");
  });
});
