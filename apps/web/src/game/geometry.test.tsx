// Board geometry marks (issue #3554, R3554000–R3554007). The engine tells which lane the Black
// Hole holds and which the slash voided, and which damage chain a Unit is in, so the board stamps
// each lane `data-lane-mark` (`game/geometry.ts`) and each chained zone `data-chain` for
// `board.css` to paint (CLAUDE.md rule 7).

import { cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { testid } from "./contract.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { baseView, emptySide, unit } from "../test/fixtures.ts";
import { renderBoard } from "../test/board.tsx";
import { readSheet } from "../test/setup.ts";

afterEach(() => {
  cleanup();
});

function laneMark(board: HTMLElement, lane: number): string | null {
  const column = board.querySelector(`[data-lane="${lane}"]`);
  if (column === null) throw new Error(`no lane ${lane}`);
  return column.getAttribute("data-lane-mark");
}

function chainOf(board: HTMLElement, side: "you" | "opponent", row: "units" | "backrow", lane: number): string | null {
  const zone = board.querySelector(`[data-testid="${testid.zone(side, row, lane)}"]`);
  if (zone === null) throw new Error(`no zone ${side} ${row} ${lane}`);
  return zone.getAttribute("data-chain");
}

describe("R3554000 the Black Hole lane and its count", () => {
  it("R3554000 draws the Black Hole lane and its count", () => {
    const board = renderBoard(
      baseView({
        you: { ...emptySide("p1") },
        blackHole: { lane: 3, swallowed: 4, capacity: 10 },
      }),
    );
    expect(laneMark(board, 3)).toBe("blackHole");
    expect(laneMark(board, 2)).toBeNull();
    const count = board.querySelector(`[data-testid="${testid.blackHoleCount}"]`);
    expect(count?.textContent).toBe("4/10");
  });

  it("#7905 the hole lane's count stands outside its grid, so the four zones keep rows 1 to 4", () => {
    const board = renderBoard(
      baseView({
        you: { ...emptySide("p1") },
        blackHole: { lane: 3, swallowed: 1, capacity: 7 },
      }),
    );
    const lane = board.querySelector('[data-lane="3"]');
    if (lane === null) throw new Error("no lane 3");
    const children = [...lane.children];
    const zones = children.filter((child) => child.classList.contains("zone"));
    const others = children.filter((child) => !child.classList.contains("zone"));
    expect(zones).toHaveLength(4);
    expect(others.map((child) => child.getAttribute("data-testid"))).toEqual([testid.blackHoleCount]);
    // Every rule naming the count takes it out of the lane's grid flow, in every layout.
    const rules = parseSheet(readSheet("src/game/board.css")).rules.filter((rule) =>
      rule.selectors.some((selector) => selector.includes(".black-hole-count")),
    );
    expect(rules.length).toBeGreaterThan(0);
    expect(rules.some((rule) => rule.decls.get("position") === "absolute")).toBe(true);
    for (const rule of rules) {
      const position = rule.decls.get("position");
      if (position !== undefined) expect(position).toBe("absolute");
    }
  });
});

describe("R3554002 the slashed lane", () => {
  it("R3554002 draws the slash", () => {
    const board = renderBoard(
      baseView({
        you: { ...emptySide("p1") },
        slashedLane: 3,
      }),
    );
    expect(laneMark(board, 3)).toBe("slashed");
    expect(laneMark(board, 4)).toBeNull();
  });
});

describe("R3554007 chained units", () => {
  it("R3554007 marks chained units", () => {
    const board = renderBoard(
      baseView({
        you: {
          ...emptySide("p1"),
          units: [unit("p1", { sharedChain: 1 }), unit("p1", { splitChain: 2 }), null, null, null],
        },
      }),
    );
    expect(chainOf(board, "you", "units", 1)).toBe("shared");
    expect(chainOf(board, "you", "units", 2)).toBe("split");
    expect(chainOf(board, "you", "units", 3)).toBeNull();
  });
});

function linked(board: HTMLElement, side: "you" | "opponent", lane: number): boolean {
  return board.querySelector(`[data-testid="${testid.chainLink(side, "units", lane)}"]`) !== null;
}

describe("R8389010 chained units drawn linked", () => {
  it("R8389010 an enemy aura's chain marks every Unit it holds and links the neighbours", () => {
    const board = renderBoard(
      baseView({
        opponent: {
          ...emptySide("p2"),
          units: [unit("p2", { auraChain: "spread" }), unit("p2", { auraChain: "spread" }), null, unit("p2", { auraChain: "spread" }), null],
        },
      }),
    );
    expect(chainOf(board, "opponent", "units", 1)).toBe("shared");
    expect(chainOf(board, "opponent", "units", 2)).toBe("shared");
    expect(chainOf(board, "opponent", "units", 4)).toBe("shared");
    expect(linked(board, "opponent", 1)).toBe(false);
    expect(linked(board, "opponent", 2)).toBe(true);
    // An empty zone between breaks the drawn link; the chain itself holds every Unit (the engine's).
    expect(linked(board, "opponent", 4)).toBe(false);
  });

  it("R8389010 a stamped chain links only its own members, and a side's own aura reads as a split", () => {
    const board = renderBoard(
      baseView({
        you: {
          ...emptySide("p1"),
          units: [unit("p1", { sharedChain: 1 }), unit("p1", { sharedChain: 1 }), unit("p1", { sharedChain: 2 }), unit("p1", { auraChain: "split" }), null],
        },
      }),
    );
    expect(linked(board, "you", 2)).toBe(true);
    expect(linked(board, "you", 3)).toBe(false);
    expect(linked(board, "you", 4)).toBe(false);
    expect(chainOf(board, "you", "units", 4)).toBe("split");
  });

  it("R8389010 the stylesheet draws the link across the gap in the chain's colour", () => {
    const css = readSheet("src/game/board.css");
    expect(css).toMatch(/\.chain-link \{[^}]*right: 100%;/);
    expect(css).toMatch(/\.zone\[data-chain="split"\] > \.chain-link \{[^}]*color: var\(--pal-copper-400\);/);
  });
});
