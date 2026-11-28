// Tests for the Statistics page's plain card (R3887000): its type line prints the card's tags whole, where the
// frame prints a crowded row's short forms (R5375000).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { PlainCard } from "./PlainText.tsx";
import { statsTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
});

describe("PlainCard", () => {
  it("R5375000 prints a card's tags whole, though its frame prints them short", () => {
    const def = CATALOG["stinkyscapeplus-004"];
    if (def === undefined) throw new Error("the catalog has no Profe Yates");
    expect(def.tags).toEqual(["Human", "Felinor", "Catalyst", "Acclaimed"]);
    render(<PlainCard def={def} />);
    const line = screen.getByTestId(statsTestid.plainCard).querySelector(".plain-card__line");
    expect(line?.textContent).toBe("Unit · Human · Felinor · Catalyst · Acclaimed");
  });
});
