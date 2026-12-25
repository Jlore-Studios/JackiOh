// R8855000: a card's count toward a goal, a spent offer and a number read off the board print in braces
// after their words, in hand, on a Unit and in the backrow, on both faces. R8855001: a card on the field
// "Improved by Spell Damage" prints its number raised and marked. The view gives every value (CLAUDE.md
// rule 7).

import type { PlayerView, PreviewValue } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import Board from "../game/Board.tsx";
import { testid } from "../game/contract.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, faceUpBackrow, unit } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";
import { hover } from "../test/ui.ts";
import { closeInspect } from "./index.ts";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  act(() => closeInspect());
  cleanup();
  vi.useRealTimers();
});

const DRAKE = "vainglorious-045";
const EATER = "vainglorious-113";
const BOW = "vainglorious-028";
const FOUNDRY = "infiniteassault-015";
const CRYSTAL_BIT = "vainglorious-053";

const FACES = [
  { face: "base", radiant: false },
  { face: "Radiant", radiant: true },
] as const;

function seated(seat: "you" | "opponent", radiant: boolean): PlayerView {
  const player = seat === "you" ? "p1" : "p2";
  const eaten: PreviewValue[] = [{ label: "eats its next Shawarma", value: 1, display: "1/3" }];
  const spent: PreviewValue[] = [{ label: "Your first attack each turn", value: 1, display: "1/1" }];
  const drones: PreviewValue[] = [{ label: "or more Drones", value: 2, display: "2/4" }];
  const side = emptySide(player, {
    units: [unit(player, { instanceId: "eater", defId: EATER, radiant, preview: eaten }), null, null, null, null],
    backrow: [
      faceUpBackrow(player, {
        instanceId: "foundry",
        defId: FOUNDRY,
        radiant,
        type: "Field Spell",
        params: { buff: 1, drones: 4, summons: 2 },
        preview: drones,
      }),
      faceUpBackrow(player, {
        instanceId: "crystal",
        defId: CRYSTAL_BIT,
        radiant,
        type: "Field Spell",
        params: { damage: 1 },
        spellDamage: 2,
      }),
      faceUpBackrow(player, { instanceId: "bow", defId: BOW, radiant, type: "Field Spell", preview: spent }),
      null,
      null,
    ],
  });
  return baseView({ [seat]: side });
}

const wordsOf = (root: HTMLElement): string => root.querySelector(".card-text")?.textContent ?? "";

describe.each(FACES)("R8855000 live counts on the $face face", ({ radiant }) => {
  it("R8855000 a hand card's count follows the words it counts", () => {
    const preview: PreviewValue[] = [{ label: "for each card in your hand", value: 4 }];
    const hand = [card({ instanceId: "drake", defId: DRAKE, radiant, preview })];
    render(withCatalog(<Board view={baseView({ you: emptySide("p1", { hand }) })} />));
    expect(wordsOf(screen.getByTestId(testid.handCard("drake")))).toContain("for each card in your hand {4}");
  });

  it.each(["you", "opponent"] as const)("R8855000 a count toward a goal and a spent offer read of their goal, on %s side", (seat) => {
    render(withCatalog(<Board view={seated(seat, radiant)} />));
    expect(wordsOf(hover(screen.getByTestId(testid.card("eater"))))).toContain("eats its next Shawarma {1/3}");
    act(() => closeInspect());
    expect(wordsOf(hover(screen.getByTestId(testid.card("foundry"))))).toContain("or more Drones {2/4}");
    act(() => closeInspect());
    expect(wordsOf(hover(screen.getByTestId(testid.card("bow"))))).toContain("Your first attack each turn {1/1}");
  });

  it("R8855001 a crystal's number is raised and marked, on either side", () => {
    for (const seat of ["you", "opponent"] as const) {
      const { unmount } = render(withCatalog(<Board view={seated(seat, radiant)} />));
      const face = hover(screen.getByTestId(testid.card("crystal")));
      expect(wordsOf(face)).toContain("Deal 3 damage. Improved by Spell Damage.");
      const raised = must(face.querySelector<HTMLElement>(".cf-tuned"), "the raised number");
      expect(raised).toHaveTextContent("3");
      expect(raised).toHaveAttribute("data-spell-damage", "2");
      expect(raised).toHaveAttribute("title", "+2 Spell Damage");
      act(() => closeInspect());
      unmount();
    }
  });
});
