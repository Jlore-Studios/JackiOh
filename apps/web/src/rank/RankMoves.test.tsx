// R2388000: the result panel's rank moves (#8996). jsdom lays nothing out, so that a move's arrival
// moves no button is proven in a browser (e2e/cypress/component/rematch-buttons.cy.tsx); here, the sheet
// holds the two rules that rests on.

import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";

import type { MatchRanksResponse, VisibleRank } from "../net/api.ts";
import { readSheet } from "../test/setup.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { rankWords } from "./rank.ts";
import RankMoves, { ResultSeats, rankMovesTestid } from "./RankMoves.tsx";

afterEach(cleanup);

function seat(username: string, you: boolean, before: VisibleRank, after: VisibleRank): MatchRanksResponse["seats"]["p1"] {
  return { profileId: `id-${username}`, username, streak: 0, you, rank: after, rankBefore: before, rankAfter: after };
}

const raisin = (played: number): VisibleRank => ({ tier: "raisin", placementsPlayed: played, placementGames: 5 });
const grape = (pips: number): VisibleRank => ({ tier: "normal", division: 2, pips, pipsPerDivision: 3, floor: "normal" });
const jlorious = (position: number): VisibleRank => ({ tier: "jlorious", position });

function crestNames(move: HTMLElement): (string | null)[] {
  return within(move)
    .getAllByRole("img")
    .map((crest) => crest.getAttribute("aria-label"));
}

function filledPips(crest: HTMLElement): number {
  return crest.querySelectorAll('.rank-crest__pip[data-filled="true"]').length;
}

describe("RankMoves", () => {
  for (const row of [
    { name: "Raisin", before: raisin(2), after: raisin(3), caption: "Raisin", filled: [2, 3] },
    { name: "Grape", before: grape(1), after: grape(2), caption: "Normal Grape II", filled: [1, 2] },
    { name: "Jlorious", before: jlorious(12), after: jlorious(9), caption: "Jlorious", filled: [0, 0] },
  ]) {
    it(`R2388000 each move is two crests named by rankWords, then the caption of the rank after: ${row.name}`, () => {
      render(<RankMoves seats={{ p1: seat("Max#3", true, row.before, row.after), p2: seat("Rowan", false, row.before, row.after) }} />);

      for (const move of screen.getAllByTestId(rankMovesTestid.move)) {
        expect(crestNames(move)).toEqual([rankWords(row.before), rankWords(row.after)]);
        expect(within(move).getAllByRole("img").map(filledPips)).toEqual(row.filled);
        expect(move.querySelector(".rank-move__caption")).toHaveTextContent(row.caption);
        if (row.after.tier === "jlorious") expect(move).toHaveTextContent("#9");
      }
    });
  }

  it("R2388000 the viewer's move is first and large from either seat", () => {
    render(<RankMoves seats={{ p1: seat("Rowan", false, grape(1), grape(0)), p2: seat("Max#3", true, grape(1), grape(2)) }} />);

    const moves = screen.getAllByTestId(rankMovesTestid.move);
    expect(moves.map((move) => move.getAttribute("data-seat"))).toEqual(["p2", "p1"]);
    expect(moves.map((move) => move.querySelector(".rank-move__name")?.textContent)).toEqual(["Max#3 (you)", "Rowan"]);
    expect(moves.map((move) => within(move).getAllByRole("img").map((crest) => crest.getAttribute("data-size")))).toEqual([
      ["large", "large"],
      ["small", "small"],
    ]);
  });

  it("R2388000 a seat whose record lacks an end shows no move, and two such seats draw nothing", () => {
    const whole = seat("Max#3", true, grape(1), grape(2));
    const { rankBefore: _dropped, ...half } = seat("Rowan", false, grape(1), grape(0));
    const { rerender, container } = render(<RankMoves seats={{ p1: whole, p2: half }} />);
    expect(screen.getAllByTestId(rankMovesTestid.move).map((move) => move.getAttribute("data-seat"))).toEqual(["p1"]);

    rerender(<RankMoves seats={{ p1: half, p2: half }} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("R10039002 each move has its player's picture, the waiting copy too, and a result with no move the two players and theirs", () => {
    const max = { ...seat("Max#3", true, grape(1), grape(2)), face: { picture: "picture-void", frame: "frame-ink" } };
    const rowan = seat("Rowan", false, grape(1), grape(0));
    const pictures = (): (string | null)[] => screen.getAllByTestId(faceTestid).map((face) => face.getAttribute("data-picture"));
    const { rerender } = render(<ResultSeats seats={{ p1: rowan, p2: max }} />);
    expect(screen.getAllByTestId(rankMovesTestid.move)).toHaveLength(2);
    expect(pictures()).toEqual(["picture-void", "picture-standard"]);
    rerender(<ResultSeats seats={{ p1: rowan, p2: max }} waiting />);
    expect(pictures()).toEqual(["picture-void", "picture-standard"]);

    const unmoved = ({ rankBefore: _before, rankAfter: _after, ...rest }: typeof max | typeof rowan): MatchRanksResponse["seats"]["p1"] => rest;
    rerender(<ResultSeats seats={{ p1: unmoved(rowan), p2: unmoved(max) }} />);
    expect(screen.queryByTestId(rankMovesTestid.move)).toBeNull();
    expect(screen.getByTestId(rankMovesTestid.faces)).toHaveTextContent("Max#3 (you)Rowan");
    expect(pictures()).toEqual(["picture-void", "picture-standard"]);
  });

  it("R2388000 the waiting block is hidden from assistive tech and holds no match-rank-move", () => {
    // A ranked result before its record: each seat has its present rank alone.
    const present = (username: string, you: boolean): MatchRanksResponse["seats"]["p1"] => ({
      profileId: `id-${username}`,
      username,
      streak: 0,
      you,
      rank: grape(1),
    });
    render(<RankMoves seats={{ p1: present("Max#3", true), p2: present("Rowan", false) }} waiting />);

    const room = screen.getByTestId(rankMovesTestid.waiting);
    expect(room).toHaveAttribute("aria-hidden", "true");
    expect(room).toHaveAttribute("data-waiting", "true");
    expect(room.querySelectorAll(".rank-move")).toHaveLength(2);
    expect(room.querySelectorAll(".rank-crest")).toHaveLength(4);
    expect(screen.queryByTestId(rankMovesTestid.move)).toBeNull();
    expect(screen.queryAllByRole("img")).toEqual([]);
    expect(readSheet("src/rank/rankMoves.css")).toMatch(/\.rank-moves\[data-waiting="true"\]\s*\{\s*visibility: hidden;/);
  });

  it("R2388000 the block never widens the panel or wraps", () => {
    const sheet = readSheet("src/rank/rankMoves.css").replace(/\/\*[\s\S]*?\*\//g, " ");
    expect(sheet).toMatch(/\.rank-moves\s*\{[^}]*contain: inline-size;/);
    expect(sheet).toMatch(/\.rank-move__name,\s*\.rank-move__row\s*\{[^}]*white-space: nowrap;/);
    expect(sheet).toMatch(/\.rank-move__caption\s*\{[^}]*text-overflow: ellipsis;/);
    expect(sheet).not.toContain("flex-wrap");
  });
});
