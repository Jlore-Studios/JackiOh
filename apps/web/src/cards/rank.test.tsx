// R7771000: a card's rank (the Vainglorious rank system) is printed on its face, a hand card's and a unit's,
// while a ranked Field Spell stands; with no rank there is no badge.

import { cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { testid } from "../game/contract.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptySide, unit } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";

afterEach(() => {
  cleanup();
});

describe("R7771000 a card's rank is printed on its face", () => {
  it("R7771000 a hand card's rank is a badge on its face", () => {
    renderBoard(baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-003", rank: 4 })] }) }));
    const badge = must(
      screen.getByTestId(testid.handCard("h1")).querySelector<HTMLElement>('[data-testid="card-rank"]'),
      "the rank badge",
    );
    expect(badge.textContent).toBe("4");
    expect(badge.getAttribute("title")).toBe("Rank 4");
  });

  it("R7771000 a unit's rank is a badge on its minion face", () => {
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "core-003", rank: 12 }), null, null, null, null],
        }),
      }),
    );
    const badge = must(
      screen.getByTestId(testid.card("u1")).querySelector<HTMLElement>('[data-testid="card-rank"]'),
      "the rank badge",
    );
    expect(badge.textContent).toBe("12");
  });

  it("R7771000 no rank, no badge", () => {
    renderBoard(baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-003" })] }) }));
    expect(screen.getByTestId(testid.handCard("h1")).querySelector('[data-testid="card-rank"]')).toBeNull();
  });
});
