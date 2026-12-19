// R8393000: a Spell in its holder's hand whose view carries `spellDamage` prints each number its definition
// marks (`spellDamage` in the catalog, R8393001) with the raise added, drawn as a moved number is, its title
// naming the Spell Damage so a reader tells it from a Buff. The face model works it out from the view; the
// client adds nothing (CLAUDE.md rule 7).

import type { CardView } from "@jackioh/shared";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import Board from "../game/Board.tsx";
import { testid } from "../game/contract.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";

afterEach(() => {
  cleanup();
});

/** (1) Lunar Eclipse: "Deal {damage} damage. Your next Spell this turn costs ({discount}) less." — 3 and 1. */
const ECLIPSE = "core-035";

function eclipse(over: Partial<CardView> = {}): CardView {
  return card({ instanceId: "s1", defId: ECLIPSE, cost: 1, params: { damage: 3, discount: 1 }, ...over });
}

function renderHand(cards: CardView[]): HTMLElement {
  render(withCatalog(<Board view={baseView({ you: emptySide("p1", { hand: cards }) })} />));
  return screen.getByTestId(testid.handCard("s1"));
}

function rulesText(root: HTMLElement): string {
  return must(root.querySelector(".cf-text-base"), "the rules box").textContent ?? "";
}

describe("R8393000 a hand Spell's numbers show its Spell Damage", () => {
  it("R8393000 draws the raised number as better with its Spell Damage label", () => {
    const root = renderHand([eclipse({ spellDamage: 2 })]);
    expect(rulesText(root)).toBe("Deal 5 damage. Your next Spell this turn costs (1) less.");
    const raised = must(root.querySelector<HTMLElement>(".cf-tuned"), "the raised number");
    expect(raised.textContent).toBe("5");
    expect(raised.getAttribute("data-way")).toBe("better");
    expect(raised.getAttribute("data-key")).toBe("damage");
    expect(raised.getAttribute("data-printed")).toBe("3");
    expect(raised.getAttribute("data-spell-damage")).toBe("2");
    expect(raised.getAttribute("title")).toBe("+2 Spell Damage");
    expect(root.querySelectorAll(".cf-tuned")).toHaveLength(1);
  });

  it("R8393000 a Buffed number shows the sum, its title the Buff and the Spell Damage", () => {
    const root = renderHand([eclipse({ params: { damage: 4, discount: 1 }, spellDamage: 2 })]);
    expect(rulesText(root)).toBe("Deal 6 damage. Your next Spell this turn costs (1) less.");
    const raised = must(root.querySelector<HTMLElement>(".cf-tuned"), "the raised number");
    expect(raised.getAttribute("title")).toBe("Better than printed: 3 · +2 Spell Damage");
    expect(raised.getAttribute("data-spell-damage")).toBe("2");
  });

  it("R8393000 with no Spell Damage the number is as printed and unmarked", () => {
    const root = renderHand([eclipse()]);
    expect(rulesText(root)).toBe("Deal 3 damage. Your next Spell this turn costs (1) less.");
    expect(root.querySelector(".cf-tuned")).toBeNull();
  });
});
