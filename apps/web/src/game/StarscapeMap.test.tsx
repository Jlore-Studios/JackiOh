// R1847000: each seat's starscape map (Stinkyscape #148 Alteran Reach) on the board, drawn from the
// view alone (CLAUDE.md rule 7): nothing before its player first travels, then every node, the one
// they stand on lit and the edge last.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { StarscapeNodeView, StarscapeView } from "@jackioh/shared";

import Board from "./Board.tsx";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { fullBoardView } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";

afterEach(cleanup);

function map(at: number): StarscapeView {
  const heal: StarscapeNodeView = { reward: "heal", amount: 3 };
  const nodes: StarscapeNodeView[] = [
    { reward: "draw", amount: 1 },
    { reward: "mana", amount: 1 },
    { reward: "damage", amount: 2 },
    ...Array.from({ length: 16 }, () => heal),
    { reward: "edge" },
  ];
  return { nodes, at };
}

describe("StarscapeMap", () => {
  it("R1847000 each seat's starscape map renders from the view alone, nothing before it is charted", () => {
    const plain = fullBoardView();
    render(<Board view={plain} />);
    expect(document.querySelectorAll(".starscape")).toHaveLength(0);
    cleanup();

    render(
      <Board
        view={{
          ...plain,
          you: { ...plain.you, starscape: map(3) },
          opponent: { ...plain.opponent, starscape: map(0) },
        }}
      />,
    );
    const own = screen.getByTestId("starscape-you");
    const nodes = [...own.querySelectorAll(".starscape-node")];
    expect(nodes).toHaveLength(20);
    expect(own.getAttribute("data-at")).toBe("3");
    expect(own.getAttribute("title")).toBe("Starscape map: node 3 of 20");
    expect(nodes[2]?.getAttribute("data-here")).toBe("true");
    expect(nodes.filter((node) => node.getAttribute("data-here") === "true")).toHaveLength(1);
    expect(nodes.filter((node) => node.getAttribute("data-visited") === "true")).toHaveLength(2);
    expect(nodes.slice(0, 4).map((node) => node.getAttribute("title"))).toEqual([
      "Draw 1",
      "Gain 1 mana",
      "Deal 2 damage to the enemy hero",
      "Heal your hero by 3",
    ]);
    expect(nodes[19]?.getAttribute("data-reward")).toBe("edge");
    expect(nodes[19]?.getAttribute("title")).toBe("The edge of the universe");

    const theirs = screen.getByTestId("starscape-opponent");
    expect(theirs.querySelectorAll(".starscape-node")).toHaveLength(20);
    expect(theirs.querySelector("[data-here]")).toBeNull();
    expect(theirs.querySelector("[data-visited]")).toBeNull();
  });
});

describe("#7094 the starscape map's rewards on touch", () => {
  it("#7094 tapping a node opens its reward words beside it, and tapping elsewhere closes it", () => {
    const plain = fullBoardView();
    render(<Board view={{ ...plain, you: { ...plain.you, starscape: map(3) } }} />);
    const own = screen.getByTestId("starscape-you");
    const nodes = [...own.querySelectorAll(".starscape-node")];
    expect(nodes).toHaveLength(20);
    for (const [nodeIndex, words] of [
      [0, "Draw 1"],
      [1, "Gain 1 mana"],
      [2, "Deal 2 damage to the enemy hero"],
      [3, "Heal your hero by 3"],
      [19, "The edge of the universe"],
    ] as const) {
      expect(nodes[nodeIndex]?.getAttribute("title")).toBe(words);
      fireEvent.click(nodes[nodeIndex]!);
      expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent(words);
      fireEvent.pointerDown(document.body);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    }
  });

  it("#7094 tapping keeps the dots' size, order and visited/here/edge states", () => {
    const plain = fullBoardView();
    render(<Board view={{ ...plain, you: { ...plain.you, starscape: map(3) } }} />);
    const own = screen.getByTestId("starscape-you");
    const nodes = [...own.querySelectorAll(".starscape-node")];
    fireEvent.click(nodes[2]!);
    fireEvent.pointerDown(document.body);
    expect([...own.querySelectorAll(".starscape-node")].map((node) => node.getAttribute("data-reward"))).toEqual(
      nodes.map((node) => node.getAttribute("data-reward")),
    );
    expect(nodes[2]?.getAttribute("data-here")).toBe("true");
    expect(nodes.filter((node) => node.getAttribute("data-visited") === "true")).toHaveLength(2);
    expect(nodes[19]?.getAttribute("data-reward")).toBe("edge");
  });
});

describe("#6937 the starscape map's digits", () => {
  it("#6937 the map's label and each reward's words write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const plain = fullBoardView();
      render(<Board view={{ ...plain, you: { ...plain.you, starscape: map(3) } }} />);
      const own = screen.getByTestId("starscape-you");
      expect(own).toHaveAttribute("data-at", "3");
      expect(own.getAttribute("title")).toBe(`Starscape map: node ${arabicDigits(3)} of ${arabicDigits(20)}`);
      const titles = [...own.querySelectorAll(".starscape-node")].map((node) => node.getAttribute("title"));
      expect(titles[0]).toBe(`Draw ${arabicDigits(1)}`);
      expect(titles[2]).toBe(`Deal ${arabicDigits(2)} damage to the enemy hero`);
      expect(titles[3]).toBe(`Heal your hero by ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });
});
