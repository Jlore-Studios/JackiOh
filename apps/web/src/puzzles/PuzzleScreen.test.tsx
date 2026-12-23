// #8360, R8360002, R8360004: a puzzle from its board to its verdict, on a scripted worker and a stubbed server.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { PuzzleAttempt } from "../net/puzzles.ts";
import { PRACTICE_PACING_FAST } from "../practice/config.ts";
import { ATTACK, puzzleHost, puzzleOf, SOLVER_UNIT, type PuzzleHostScript } from "../test/puzzleHost.ts";
import { at, refusal, signIn, stubServer, type Handler, type StubServer } from "../test/stubServer.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import { PUZZLE_SOLUTION_STEP_MS } from "./config.ts";
import { PuzzleScreen, type PuzzleScreenProps } from "./PuzzleScreen.tsx";
import { puzzleTestid } from "./testids.ts";

const PUZZLE = puzzleOf("puzzle-one");
const BACK = "/puzzles?tier=easy";

const RATED: PuzzleAttempt = {
  verdict: { solved: true, reason: "the enemy hero fell on the solver's turn", finalHash: "h" },
  rated: true,
  counted: true,
  tooFast: false,
  rating: { before: 1000, after: 1012 },
  puzzleRating: { before: 812, after: 800 },
  solved: { easy: 1, medium: 0, hard: 0 },
};

function attempts(...replies: (PuzzleAttempt | number)[]): Handler {
  const queue = [...replies];
  return ({ method, path }) => {
    if (method === "POST" && path === "/api/puzzles/attempts") {
      const next = queue.length > 1 ? queue.shift() : queue[0];
      if (typeof next === "number") return refusal(next, "refused", "that puzzle was retired; ask for the next");
      return { status: 200, body: next };
    }
    if (path === `/api/puzzles/${PUZZLE.id}/solution`) {
      return {
        status: 200,
        body: {
          puzzleId: PUZZLE.id,
          log: [
            { ...ATTACK, playerId: "p1", nonce: "s0" },
            { type: "endTurn", playerId: "p1", nonce: "s1" },
          ],
          finalHash: "h",
        },
      };
    }
    return undefined;
  };
}

function open(host: PuzzleHostScript, over: Partial<PuzzleScreenProps> = {}): void {
  render(
    <PuzzleScreen
      puzzle={PUZZLE}
      mode="infinite"
      heading="Easy puzzle"
      signedIn
      back={BACK}
      next={{ label: "Next puzzle", onNext: () => undefined }}
      hostFactory={host.factory}
      pacing={PRACTICE_PACING_FAST}
      {...over}
    />,
  );
}

async function board(): Promise<HTMLElement> {
  return await screen.findByTestId(puzzleTestid.screen);
}

async function attack(): Promise<void> {
  fireEvent.click(await screen.findByTestId(testid.card(SOLVER_UNIT)));
  fireEvent.click(screen.getByTestId(testid.hero("opponent")));
}

async function submit(): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
  });
  fireEvent.click(screen.getByTestId(testid.endTurn));
}

/** The result panel once it names `word`. */
async function verdict(word: string): Promise<HTMLElement> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.result)).toHaveTextContent(word);
  });
  return screen.getByTestId(testid.result);
}

let server: StubServer;

beforeEach(() => {
  at("/puzzles/infinite?tier=easy");
  signIn();
  server = stubServer(attempts(RATED));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  resetLocaleForTests();
});

describe("R8360002 the puzzle's board", () => {
  it("R8360002 End turn reads Submit, with no Offer draw and no Concede", async () => {
    const host = puzzleHost();
    open(host);
    await board();
    expect(host.started()).toEqual([PUZZLE.id]);
    expect(screen.getByTestId(testid.endTurn)).toHaveTextContent("Submit");
    expect(screen.queryByTestId(testid.offerDraw)).toBeNull();
    expect(screen.queryByTestId(testid.concede)).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Easy puzzle");
    // R8352001: the automatic turn end is the engine's to refuse, so the board never sends the preference.
    expect(host.acted()).toEqual([]);
  });

  it.each<[PuzzleGoal, string]>([
    [{ kind: "lethal" }, "Defeat the enemy hero this turn."],
    [{ kind: "win" }, "Win the game this turn"],
    [{ kind: "clearBoard" }, "Leave no enemy Unit standing"],
    [{ kind: "reachHealth", n: 23 }, "Have at least 23 Health"],
    [{ kind: "mirror" }, "match the enemy's lane by lane"],
    [{ kind: "survive" }, "Survive the enemy's next turn. After you Submit, every enemy Unit that can attack attacks"],
  ])("R8360002 the banner states the goal %o in words", async (goal, words) => {
    open(puzzleHost(), { puzzle: puzzleOf("puzzle-goal", goal) });
    await board();
    expect(screen.getByTestId(puzzleTestid.goal)).toHaveTextContent(words);
  });

  it("R8360000 Undo takes the last move back and Reset them all, each off with no move made", async () => {
    const host = puzzleHost();
    open(host);
    await board();
    expect(screen.getByTestId(puzzleTestid.undo)).toBeDisabled();
    expect(screen.getByTestId(puzzleTestid.reset)).toBeDisabled();

    await attack();
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.undo)).toBeEnabled();
    });
    expect(host.acted()).toEqual([ATTACK]);
    fireEvent.click(screen.getByTestId(puzzleTestid.undo));
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.undo)).toBeDisabled();
    });
    expect(host.count("undo")).toBe(1);

    await attack();
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.reset)).toBeEnabled();
    });
    fireEvent.click(screen.getByTestId(puzzleTestid.reset));
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.reset)).toBeDisabled();
    });
    expect(host.count("reset")).toBe(1);
  });

  it("R8360002 a puzzle that would not start says why, and Try again builds it again", async () => {
    const host = puzzleHost({ startFails: 1 });
    open(host);
    expect(await screen.findByTestId(puzzleTestid.failed)).toHaveTextContent("the puzzle's position is refused");
    fireEvent.click(screen.getByTestId(puzzleTestid.retry));
    await board();
    expect(host.started()).toEqual([PUZZLE.id, PUZZLE.id]);
  });
});

describe("R8360002 the verdict", () => {
  it("R8360002 Submit posts the machine's log once and shows Solved, the rating's move and Next puzzle", async () => {
    const onNext = vi.fn();
    open(puzzleHost(), { next: { label: "Next puzzle", onNext } });
    await board();
    await attack();
    await submit();
    const panel = await verdict("Solved");
    expect(panel).toHaveAttribute("data-outcome", "win");
    expect(await within(panel).findByTestId(puzzleTestid.move)).toHaveTextContent("Your puzzle rating: 1,000 → 1,012 (up 12)");
    const posts = server.to("POST", "/api/puzzles/attempts");
    expect(posts).toHaveLength(1);
    expect(posts[0]?.body).toEqual({
      puzzleId: PUZZLE.id,
      mode: "infinite",
      log: [
        { ...ATTACK, playerId: "p1", nonce: "h0" },
        { type: "endTurn", playerId: "p1", nonce: "h1" },
      ],
      clientMs: expect.any(Number) as number,
    });
    fireEvent.click(within(panel).getByTestId(puzzleTestid.next));
    expect(onNext).toHaveBeenCalledOnce();
  });

  it("R8360002 a submitted turn plays no Draw and wears the verdict's word", async () => {
    open(puzzleHost({ solved: [false] }), { signedIn: false });
    await board();
    await submit();
    const panel = await verdict("Not solved");
    expect(panel).toHaveAttribute("data-outcome", "loss");
    expect(panel).toHaveTextContent("Goal missed: Defeat the enemy hero this turn.");
    expect(panel).not.toHaveTextContent("Draw");
    expect(panel).toHaveAttribute("data-revealed", "true");
  });

  it("R8360002 a win under a goal it does not reach reads Not solved, never a win", async () => {
    open(puzzleHost({ solved: [false], attackWins: true }), { puzzle: puzzleOf("puzzle-clear", { kind: "clearBoard" }), signedIn: false });
    await board();
    await attack();
    const panel = await verdict("Not solved");
    expect(panel).toHaveAttribute("data-reason", "puzzle-submitted");
  });

  it("R8360002 a guest sees the machine's verdict, Sign in to keep a rating, and nothing is sent", async () => {
    open(puzzleHost(), { signedIn: false });
    await board();
    await submit();
    const panel = await verdict("Solved");
    expect(within(panel).getByTestId(puzzleTestid.guest)).toHaveTextContent("Sign in to keep a rating");
    expect(within(panel).queryByTestId(puzzleTestid.resultSolution)).toBeNull();
    // The music's files are the page's own; nothing goes to the API.
    expect(server.calls.filter(({ path }) => path.startsWith("/api/"))).toEqual([]);
  });

  it("R8360002 Undo reopens a finished puzzle, and its next Submit is an attempt of its own", async () => {
    server = stubServer(attempts({ ...RATED, verdict: { solved: false, reason: "no" } }, { ...RATED, rated: false, rating: null }));
    const host = puzzleHost({ solved: [false, true] });
    open(host);
    await board();
    await submit();
    await verdict("Not solved");
    fireEvent.click(screen.getByTestId(puzzleTestid.undo));
    await waitFor(() => {
      expect(screen.queryByTestId(testid.result)).toBeNull();
    });
    await submit();
    const panel = await verdict("Solved");
    expect(await within(panel).findByTestId(puzzleTestid.note)).toHaveTextContent("Only your first try");
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(2);
  });

  it("R8360002 an attempt that did not arrive says so, and Try again sends the same one", async () => {
    server = stubServer(attempts(500, RATED));
    open(puzzleHost());
    await board();
    await submit();
    const panel = await verdict("Solved");
    expect(await within(panel).findByTestId(puzzleTestid.saveFailed)).toHaveTextContent("Your attempt wasn't saved.");
    fireEvent.click(within(panel).getByTestId(puzzleTestid.saveRetry));
    expect(await within(panel).findByTestId(puzzleTestid.move)).toHaveTextContent("1,012");
    const [first, second] = server.to("POST", "/api/puzzles/attempts");
    expect(second?.body).toEqual(first?.body);
  });

  it.each([
    ["too quick to count", { ...RATED, rated: false, counted: false, tooFast: true, rating: null }, "too quick"],
    ["retired", 409, "out of play"],
  ] as const)("R8360002 an attempt that was %s says why no rating moved", async (_what, reply, words) => {
    server = stubServer(attempts(reply));
    open(puzzleHost());
    await board();
    await submit();
    const panel = await verdict("Solved");
    expect(await within(panel).findByTestId(puzzleTestid.note)).toHaveTextContent(words);
  });
});

describe("R8360004 the solution", () => {
  it("R8360004 is offered after an attempt, plays out on the board and is no attempt itself", async () => {
    server = stubServer(attempts({ ...RATED, verdict: { solved: false, reason: "no" } }));
    const host = puzzleHost({ solved: [false] });
    open(host);
    await board();
    expect(screen.queryByTestId(puzzleTestid.solution)).toBeNull();
    await submit();
    const panel = await verdict("Not solved");
    const show = await within(panel).findByTestId(puzzleTestid.resultSolution);

    fireEvent.click(show);
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.goal)).toHaveTextContent("Solution");
    });
    expect(host.count("reset")).toBe(1);
    // Nothing is the player's to press while it plays.
    expect(screen.getByTestId(testid.endTurn)).toBeDisabled();
    expect(screen.queryByTestId(puzzleTestid.undo)).toBeNull();

    await waitFor(
      () => {
        expect(host.acted()).toEqual([{ type: "endTurn" }, ATTACK, { type: "endTurn" }]);
      },
      { timeout: PUZZLE_SOLUTION_STEP_MS * 4 },
    );
    const end = await verdict("Solution");
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
    expect(host.count("puzzleReport")).toBe(1);

    fireEvent.click(within(end).getByTestId(puzzleTestid.again));
    await waitFor(() => {
      expect(screen.getByTestId(puzzleTestid.goal)).toHaveTextContent("Goal");
    });
    expect(screen.queryByTestId(testid.result)).toBeNull();
    expect(host.count("puzzleReport")).toBe(1);
  });

  it("R8360004 a puzzle tried before offers it at once, and a refusal says why", async () => {
    server = stubServer(({ path }) => (path.endsWith("/solution") ? refusal(409, "busy", "finish your Puzzle Rush first") : undefined));
    open(puzzleHost(), { attempted: true });
    await board();
    fireEvent.click(screen.getByTestId(puzzleTestid.solution));
    expect(await screen.findByTestId("action-error")).toHaveTextContent("finish your Puzzle Rush first");
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.getByTestId(puzzleTestid.goal)).toHaveTextContent("Goal");
  });
});
