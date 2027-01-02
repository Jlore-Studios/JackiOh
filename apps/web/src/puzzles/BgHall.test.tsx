// R9975002: Battlegrounds' Hall of Fame on the card game's screen, with a stubbed server that judges a try by the real
// module as the real one does.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgAction, BgPuzzle } from "@jackioh/run";

import { bgTestid } from "../battlegrounds/testids.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import type { BgAttemptAnswer, BgPuzzleHall } from "../net/battlegroundsPuzzles.ts";
import { announceAccountChange } from "../net/gate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { settle } from "../test/settle.ts";
import { setReducedMotion } from "../test/setup.ts";
import { at, meBody, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { battlegrounds } from "../wasm/index.ts";
import cases from "../wire/generated/bgPuzzleVerdict.json";
import { bgBoard } from "./boardChunk.ts";
import { puzzlesTestid } from "./testids.ts";

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

const BASE = "/api/battlegrounds/puzzles";
const HALL = "/puzzles/hall-of-fame?game=battlegrounds";
const COUNT = 3;
const HINTS = ["Look at the left.", "Look at the middle.", "Look at the right."];

const idOf = (number: number): string => `bg-hof-0${String(number)}`;
const here = (): string => window.location.pathname + window.location.search;
const press = (id: string): void => {
  fireEvent.click(screen.getByTestId(id));
};

/** The crate's own puzzle that the empty line misses, under this build's version. */
function missed(): BgPuzzle {
  const answer = battlegrounds("puzzleVersion");
  if (answer.answer !== "puzzleVersion") throw new Error("no version");
  const { puzzle } = cases[1] as unknown as { puzzle: Omit<BgPuzzle, "version"> };
  return { ...puzzle, version: answer.version };
}

/** The puzzles of these numbers solved. */
function hallOf(solved: readonly number[]): BgPuzzleHall {
  const puzzle = missed();
  const puzzles = Array.from({ length: COUNT }, (_, index) => ({
    title: `Stand-in ${String(index + 1)}`,
    hint: HINTS[index] ?? "",
    solved: solved.includes(index + 1),
    puzzle: { id: idOf(index + 1), tier: "easy" as const, rating: 500 + 100 * index, puzzle },
  }));
  return { puzzles, solved: solved.length };
}

/** A server whose next answers say `solves`, and which keeps what is solved. */
function serve({ solved = [], solves = true, attempts, open = true }: { solved?: number[]; solves?: boolean; attempts?: () => Reply; open?: boolean } = {}): StubServer {
  const kept = [...solved];
  return stubServer((call) => {
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody({ battlegroundsOpen: open }) };
      case "GET /api/battlegrounds/constants":
        return { status: 200, body: { open } };
      case `GET ${BASE}/hall`:
        return { status: 200, body: hallOf(kept) };
      case "GET /api/puzzles/hall":
        return { status: 200, body: { puzzles: [], solved: 0, rewards: [{ cosmeticId: "card-back-qed", at: 20 }], granted: [] } };
      case `POST ${BASE}/hall/attempts`: {
        if (attempts !== undefined) return attempts();
        const { puzzleId, log } = call.body as { puzzleId: string; log: BgAction[] };
        const judged = battlegrounds({ puzzleVerdict: { puzzle: missed(), log } });
        if (judged.answer !== "puzzleVerdict") throw new Error(JSON.stringify(judged));
        const number = Number(puzzleId.slice(-1));
        const counted = solves && !kept.includes(number);
        if (counted) kept.push(number);
        const answer: BgAttemptAnswer = {
          verdict: { ...judged.verdict, solved: solves },
          rated: false,
          counted,
          tooFast: false,
          rating: null,
          puzzleRating: null,
          solved: null,
        };
        return { status: 200, body: answer };
      }
      default:
        if (call.method === "GET" && /^\/api\/battlegrounds\/puzzles\/hall\/[^/]+\/solution$/u.test(call.path)) {
          return { status: 200, body: { puzzleId: "", log: [], told: [], why: "" } };
        }
        return undefined;
    }
  });
}

async function openPuzzle(number: number): Promise<void> {
  at(`${HALL}&puzzle=${idOf(number)}`);
  render(<PuzzlesPage />);
  await screen.findByTestId(puzzlesTestid.board);
  await settle();
}

async function submit(): Promise<HTMLElement> {
  press(puzzlesTestid.submit);
  fireEvent.click(await screen.findByTestId(bgTestid.skip));
  fireEvent.click(await screen.findByTestId(bgTestid.next));
  return screen.findByTestId(puzzlesTestid.result);
}

beforeAll(async () => {
  battlegrounds("content");
  await bgBoard.load();
});

beforeEach(() => {
  setReducedMotion(true);
  window.localStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  noteBattlegroundsOpen(true);
  signIn();
  announceAccountChange();
});

afterEach(() => {
  setReducedMotion(false);
  cleanup();
  noteBattlegroundsOpen(null);
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  at("/");
});

describe("R9975002 Battlegrounds' Hall of Fame", () => {
  it("R9975002 lists its puzzles in order with the solved ones marked, no card back and no hint", async () => {
    const server = serve({ solved: [2] });
    at(HALL);
    render(<PuzzlesPage />);
    expect(await screen.findByTestId(puzzlesTestid.hallSolved)).toHaveTextContent("Solved: 1 of 3");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Battlegrounds: Puzzle hall of fame");
    const tiles = [1, 2, 3].map((number) => screen.getByTestId(puzzlesTestid.hallPuzzle(idOf(number))));
    expect(tiles.map((tile) => tile.dataset["state"])).toEqual(["unsolved", "solved", "unsolved"]);
    expect(tiles[1]).toHaveTextContent(/2\. Stand-in 2/u);
    expect(tiles[1]).toHaveTextContent("Solved · Rating 600");
    const said = screen.getByTestId(puzzlesTestid.hallScreen).textContent;
    expect(said).not.toContain("card back");
    for (const hint of HINTS) expect(said).not.toContain(hint);
    expect(server.calls.filter(({ path }) => path.startsWith("/api/puzzles"))).toEqual([]);

    fireEvent.click(tiles[0] as HTMLElement);
    expect(here()).toBe(`${HALL}&puzzle=${idOf(1)}`);
    expect(await screen.findByRole("heading", { level: 1, name: "Stand-in 1" })).toBeInTheDocument();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(here()).toBe(HALL);
  });

  it("R9975002 shows the hint only when asked, and closes it for the next puzzle", async () => {
    const server = serve();
    await openPuzzle(1);
    expect(screen.queryByText(HINTS[0] ?? "")).toBeNull();
    press(puzzlesTestid.hint);
    expect(screen.getByTestId(puzzlesTestid.hintText)).toHaveTextContent(HINTS[0] ?? "");
    press(puzzlesTestid.hintClose);
    expect(screen.queryByTestId(puzzlesTestid.hintText)).toBeNull();

    const result = await submit();
    expect(result).toHaveTextContent("Solved!");
    expect(screen.queryByTestId(puzzlesTestid.resultNote), "nothing is said of a rating").toBeNull();
    const sent = server.to("POST", `${BASE}/hall/attempts`)[0];
    expect(sent?.body).toMatchObject({ puzzleId: idOf(1), version: missed().version, log: [] });
    press(puzzlesTestid.next);
    await waitFor(() => {
      expect(here()).toBe(`${HALL}&puzzle=${idOf(2)}`);
    });
    expect(await screen.findByRole("heading", { level: 1, name: "Stand-in 2" })).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.hintText)).toBeNull();
    press(puzzlesTestid.hint);
    expect(screen.getByTestId(puzzlesTestid.hintText)).toHaveTextContent(HINTS[1] ?? "");
  });

  it("R9975002 offers the solution once the puzzle is solved", async () => {
    serve({ solves: false });
    await openPuzzle(1);
    expect(await submit()).toHaveTextContent("Not solved");
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    cleanup();

    serve();
    await openPuzzle(1);
    await submit();
    expect(screen.getByTestId(puzzlesTestid.solution)).toBeEnabled();
  });

  it("R9975002 offers the solution of a puzzle solved before, whatever this try came to", async () => {
    const server = serve({ solved: [1], solves: false });
    await openPuzzle(1);
    await submit();
    press(puzzlesTestid.solution);
    await waitFor(() => {
      expect(server.to("GET", `${BASE}/hall/${idOf(1)}/solution`)).toHaveLength(1);
    });
    expect(await screen.findByTestId(puzzlesTestid.solutionStep)).toBeInTheDocument();
  });

  it("R9975002 a guest plays, is offered no solution and is told what an account keeps", async () => {
    window.localStorage.clear();
    announceAccountChange();
    serve();
    at(HALL);
    render(<PuzzlesPage />);
    await screen.findByTestId(puzzlesTestid.signIn);
    expect(screen.getByTestId(puzzlesTestid.hallScreen)).toHaveTextContent("Sign in to keep your solves.");
    expect(screen.queryByTestId(puzzlesTestid.hallSolved)).toBeNull();
    fireEvent.click(screen.getByTestId(puzzlesTestid.hallPuzzle(idOf(1))));
    await screen.findByTestId(puzzlesTestid.board);
    await settle();
    await submit();
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Sign in to keep your solves.");
  });

  it("R9975002 a puzzle whose cards changed under it says to open it again", async () => {
    serve({ attempts: () => refusal(409, "conflict", "The rules have changed.") });
    await openPuzzle(1);
    press(puzzlesTestid.submit);
    expect(await screen.findByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Open it again from the list.");
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
  });

  it("R9975002 with the mode closed the address is the card game's Hall of Fame", async () => {
    noteBattlegroundsOpen(false);
    const server = serve({ open: false });
    at(HALL);
    render(<PuzzlesPage />);
    expect(await screen.findByTestId(puzzlesTestid.hallReward("card-back-qed"))).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(/^Puzzle hall of fame$/u);
    expect(server.calls.filter(({ path }) => path.startsWith(BASE))).toEqual([]);
  });
});
