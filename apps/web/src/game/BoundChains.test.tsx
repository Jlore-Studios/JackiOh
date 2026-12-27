// R9686000: the chains around a Bound hand card. The engine puts the Bind on the card's view and the board
// only draws it (CLAUDE.md rule 7).

import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { readSheet } from "../test/setup.ts";
import { testid } from "./contract.ts";

afterEach(cleanup);

function boundHand(turns: number): void {
  renderBoard(
    baseView({
      you: emptySide("p1", {
        mana: { current: 4, max: 4 },
        hand: [
          card({ instanceId: "bound", defId: "core-020", cost: 2, enchantments: [{ kind: "bind", turns }] }),
          card({ instanceId: "free", defId: "core-008", cost: 1 }),
        ],
      }),
    }),
  );
}

describe("R9686000 a Bound hand card's chains", () => {
  it("R9686000 a Bound card wears chains with its turns on the padlock, and a card with no Bind wears none", () => {
    boundHand(2);
    const chains = within(screen.getByTestId(testid.handCard("bound"))).getByTestId(testid.bound("bound"));
    expect(chains.getAttribute("data-turns")).toBe("2");
    const lock = chains.querySelector(".bound-chains-lock");
    expect(lock?.getAttribute("title")).toBe("Bound: can't be played for 2 turns");
    expect(lock?.querySelector("[aria-hidden]")?.textContent).toBe("2");
    expect(screen.queryByTestId(testid.bound("free"))).toBeNull();
  });

  it("R9686000 on its last turn the words say this turn", () => {
    boundHand(1);
    expect(screen.getByTestId(testid.bound("bound")).querySelector(".bound-chains-lock")?.getAttribute("title")).toBe("Bound: can't be played this turn");
  });

  it("R9686000 the film takes no pointer event, so the card under it still opens", () => {
    const css = readSheet("src/game/bound.css");
    expect(css).toMatch(/\.bound-chains \{[^}]*pointer-events: none;/);
    expect(css).toMatch(/\.bound-chains-lock \{[^}]*pointer-events: auto;/);
  });
});
