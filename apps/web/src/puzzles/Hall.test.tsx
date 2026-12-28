// #8366: the Puzzle Hall of Fame's screen, with a stubbed server and a scripted host. R8366000: the tiles; R8366002: the
// solution only once solved; R8366003: the bars to each card back, a grant shown, and the card back then owned in the
// Collection with no reload; R9100000: an answered try reads the hall again behind the board.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { resetOwnedFullArtForTests, ViewerAccountCosmetics } from "../cards/ownedFullArt.ts";
import AccountCosmeticTiles from "../collection/AccountCosmeticTiles.tsx";
import { collectionTestid } from "../collection/collection.ts";
import { testid } from "../game/contract.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { getOwnedCosmetics } from "../net/api.ts";
import { announceAccountChange } from "../net/gate.ts";
import type { AttemptAnswer, PuzzleHall } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { pressBack } from "../test/history.ts";
import { settle } from "../test/settle.ts";
import { setReducedMotion } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { at, meBody, refusal, signIn, stubServer, type Reply, type StubServer } from "../test/stubServer.ts";
import { heldReply } from "./test/heldLines.ts";
import { SUBMITTED_LOG, puzzleFixture, puzzleHost, type PuzzleHost } from "./test/host.ts";
import { loadPuzzleBoard } from "./boardChunk.ts";
import { puzzlesTestid } from "./testids.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()) }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

const PROOF = "card-back-proof-by-construction";
const QED = "card-back-qed";
const COUNT = 20;

function idOf(number: number): string {
  return `hof-${String(number).padStart(2, "0")}`;
}

/** The first `solved` puzzles solved. */
function hallOf(solved: number, granted: string[] = []): PuzzleHall {
  return {
    puzzles: Array.from({ length: COUNT }, (_, index) => ({
      title: `Stand-in ${String(index + 1)}`,
      puzzle: puzzleFixture(idOf(index + 1), { tier: "hallOfFame", rating: 1200 + 80 * index }),
      solved: index < solved,
    })),
    solved,
    rewards: [
      { cosmeticId: PROOF, at: 10 },
      { cosmeticId: QED, at: 20 },
    ],
    granted,
  };
}

/** `hall` with the puzzles of these numbers marked as `solved` says. */
function marked(hall: PuzzleHall, numbers: number[], solved: boolean): PuzzleHall {
  const puzzles = hall.puzzles.map((each, index) => (numbers.includes(index + 1) ? { ...each, solved } : each));
  return { ...hall, puzzles, solved: puzzles.filter((each) => each.solved).length };
}

function solve(over: Partial<AttemptAnswer> = {}): AttemptAnswer {
  return {
    verdict: { solved: true, reason: "judged" },
    rated: false,
    counted: true,
    tooFast: false,
    rating: null,
    puzzleRating: null,
    solved: { easy: 0, medium: 1, hard: 0 },
    granted: [],
    ...over,
  };
}

/**
 * The Hall of Fame as each read in turn finds it, the last one staying. The account owns no card back until
 * an answer here has granted one, when `keeps` is set.
 */
function serve(reads: (PuzzleHall | Promise<Reply> | Reply)[], answer: AttemptAnswer = solve(), keeps = false, later: AttemptAnswer[] = []): StubServer {
  let read = 0;
  let tries = 0;
  const owned: string[] = [];
  const grant = (ids: readonly string[]): void => {
    if (keeps) owned.push(...ids);
  };
  return stubServer((call) => {
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody() };
      case "GET /api/cosmetics":
        return { status: 200, body: { cards: [], account: [...owned] } };
      case "GET /api/puzzles/hall": {
        read += 1;
        const found = reads[Math.min(read, reads.length) - 1] as PuzzleHall | Promise<Reply> | Reply;
        if (found instanceof Promise || "status" in found) return found;
        grant(found.granted);
        return { status: 200, body: found };
      }
      case "POST /api/puzzles/attempts": {
        // `later` answers the tries after the first, in turn.
        const body = later[tries - 1] ?? answer;
        tries += 1;
        grant(body.granted);
        return { status: 200, body };
      }
      default:
        return undefined;
    }
  });
}

function open(path = "/puzzles/hall-of-fame", host: PuzzleHost = puzzleHost()): PuzzleHost {
  at(path);
  render(<PuzzlesPage hostFactory={host.factory} />);
  return host;
}

/** The first Back closes the result, the second leaves the puzzle for the list. */
async function backToList(): Promise<void> {
  await pressBack();
  expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
  await pressBack();
}

function barValues(): number[] {
  return [PROOF, QED].map((id) => Number(within(screen.getByTestId(puzzlesTestid.hallReward(id))).getByRole("progressbar").getAttribute("value")));
}

/**
 * The Collection's card backs as main.tsx gates them: whether PROOF is owned once the ownership read has
 * answered. It is left again, so no provider is mounted while a puzzle is played.
 */
async function collectionOwns(owns: boolean): Promise<void> {
  const collection = render(
    <ViewerAccountCosmetics token="e2e-token" gated>
      <AccountCosmeticTiles />
    </ViewerAccountCosmetics>,
  );
  await settle();
  expect(screen.getByTestId(collectionTestid.tile(PROOF))).toHaveAttribute("data-owned", String(owns));
  collection.unmount();
}

async function submit(): Promise<HTMLElement> {
  fireEvent.click(await screen.findByTestId(testid.endTurn));
  const result = await screen.findByTestId(puzzlesTestid.result);
  await waitFor(() => {
    expect(result).toHaveAttribute("data-sent", "answered");
  });
  return result;
}

// R9337000: the board is a chunk of its own; in before a test waits for one, as it is behind the menu in a browser.
beforeAll(async () => {
  await loadPuzzleBoard();
});

beforeEach(() => {
  // No execution (R9269003) holds a solved try's dialog back.
  setReducedMotion(true);
  window.localStorage.clear();
  clearReadCache();
  resetOwnedFullArtForTests();
  resetLocaleForTests();
  signIn();
  announceAccountChange();
});

afterEach(() => {
  setReducedMotion(false);
  cleanup();
  vi.unstubAllGlobals();
  at("/");
});

describe("the Puzzle Hall of Fame", () => {
  it("R9218000 the Hall of Fame shows a skeleton while it is read", async () => {
    const hall = heldReply();
    serve([hall.reply]);
    open();
    const page = await screen.findByTestId(puzzlesTestid.hallScreen);
    const loading = within(page).getByTestId(puzzlesTestid.loading);
    expectSkeleton(loading, "rows");
    expect(loading).toHaveTextContent("Loading the hall of fame…");
    hall.release({ status: 200, body: hallOf(3) });
    expect(await screen.findByTestId(puzzlesTestid.hallSolved)).toHaveTextContent("Solved: 3 of 20");
    expect(within(page).queryByTestId(puzzlesTestid.loading)).toBeNull();
  });

  it("R8366000 has a tile per puzzle in order, with its title, rating and mark, every one open", async () => {
    serve([hallOf(2)]);
    open();
    expect(await screen.findByRole("heading", { name: "Puzzle hall of fame" })).toBeInTheDocument();
    const tiles = within(await screen.findByRole("list", { name: "Puzzles" })).getAllByRole("button");
    expect(tiles).toHaveLength(COUNT);
    expect(tiles.map((tile) => tile.dataset.state)).toEqual(Array.from({ length: COUNT }, (_, index) => (index < 2 ? "solved" : "unsolved")));
    expect(tiles[0]).toHaveTextContent("1. Stand-in 1");
    expect(tiles[0]).toHaveTextContent("Solved · Rating 1,200");
    expect(tiles[19]).toHaveTextContent("20. Stand-in 20");
    expect(tiles[19]).not.toHaveTextContent("Solved");
    for (const tile of tiles) expect(tile).toBeEnabled();
    expect(screen.getByTestId(puzzlesTestid.hallSolved)).toHaveTextContent("Solved: 2 of 20");
  });

  it.each([
    [7, [7, 7], ["false", "false"]],
    [10, [10, 10], ["true", "false"]],
    [20, [10, 20], ["true", "true"]],
  ])("R8366003 with %i solved, a bar runs to each card back, drawn beside it", async (solved, values, earned) => {
    serve([hallOf(solved)]);
    open();
    const rows = [await screen.findByTestId(puzzlesTestid.hallReward(PROOF)), screen.getByTestId(puzzlesTestid.hallReward(QED))];
    expect(rows.map((row) => within(row).getByRole("progressbar")).map((bar) => [Number(bar.getAttribute("value")), Number(bar.getAttribute("max"))])).toEqual([
      [values[0], 10],
      [values[1], 20],
    ]);
    expect(rows.map((row) => row.dataset.earned)).toEqual(earned);
    expect(rows[0]).toHaveTextContent("Proof by Construction");
    expect(rows[1]).toHaveTextContent("Q.E.D.");
    expect(rows[0]?.querySelector(".cf-back")).toHaveAttribute("data-card-back", PROOF);
    expect(rows[1]?.querySelector(".cf-back")).toHaveAttribute("data-card-back", QED);
    expect(screen.queryByTestId(puzzlesTestid.hallEarned)).toBeNull();
  });

  it("R8366003 a solve that earns a card back shows it, and the owned cosmetics are read afresh", async () => {
    const server = serve([hallOf(9), hallOf(10)], solve({ granted: [PROOF] }));
    await getOwnedCosmetics("e2e-token");
    open();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-10")));
    expect(window.location.search).toBe("?puzzle=hof-10");
    const result = await submit();
    expect(server.to("POST", "/api/puzzles/attempts")[0]?.body).toEqual({ puzzleId: "hof-10", mode: "hall", log: SUBMITTED_LOG, clientMs: expect.any(Number) as number });
    expect(within(result).getByTestId(puzzlesTestid.hallEarned)).toHaveTextContent("You earned the Proof by Construction card back.");
    expect(result.querySelector(`.cf-back[data-card-back="${PROOF}"]`)).not.toBeNull();
    expect(within(result).queryByTestId(puzzlesTestid.resultNote)).toBeNull();
    await getOwnedCosmetics("e2e-token");
    expect(server.to("GET", "/api/cosmetics")).toHaveLength(2);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-10"))).toHaveAttribute("data-state", "solved");
    });
  });

  it("R8366003 a card back the read itself granted is shown, and stays through the next read", async () => {
    serve([hallOf(12, [PROOF]), hallOf(12)]);
    open();
    expect(await screen.findByTestId(puzzlesTestid.hallEarned)).toHaveTextContent("Proof by Construction");
    fireEvent.click(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-13")));
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(await screen.findByTestId(puzzlesTestid.hallEarned)).toHaveTextContent("Proof by Construction");
  });

  it("R8366003 a card back a solve earned is owned in the Collection with no reload", async () => {
    const server = serve([hallOf(9), hallOf(10)], solve({ granted: [PROOF] }), true);
    await collectionOwns(false);
    open("/puzzles/hall-of-fame?puzzle=hof-10");
    await submit();
    await collectionOwns(true);
    expect(server.to("GET", "/api/cosmetics")).toHaveLength(2);
  });

  it("R8366003 a card back a Hall of Fame read granted is owned in the Collection with no reload", async () => {
    const server = serve([hallOf(12, [PROOF])], solve(), true);
    await collectionOwns(false);
    open();
    await screen.findByTestId(puzzlesTestid.hallEarned);
    await collectionOwns(true);
    expect(server.to("GET", "/api/cosmetics")).toHaveLength(2);
  });

  it("R8366003 a solve that earns nothing reads the owned cosmetics no more", async () => {
    const server = serve([hallOf(4), hallOf(5)], solve(), true);
    await collectionOwns(false);
    open("/puzzles/hall-of-fame?puzzle=hof-05");
    await submit();
    await collectionOwns(false);
    expect(server.to("GET", "/api/cosmetics")).toHaveLength(1);
  });

  it("R9110000 leaving a Hall of Fame puzzle asks nothing", async () => {
    serve([hallOf(1)]);
    open("/puzzles/hall-of-fame?puzzle=hof-02");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(screen.queryByTestId(puzzlesTestid.leaveDialog)).toBeNull();
    expect(window.location.pathname + window.location.search).toBe("/puzzles/hall-of-fame");
  });

  it("R8366002 the solution is offered once the puzzle is solved, before or now", async () => {
    serve([hallOf(1)], solve({ verdict: { solved: false, reason: "judged" }, counted: false }));
    open("/puzzles/hall-of-fame?puzzle=hof-02", puzzleHost([false]));
    await submit();
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    cleanup();
    open("/puzzles/hall-of-fame?puzzle=hof-01", puzzleHost([false]));
    await submit();
    expect(screen.getByTestId(puzzlesTestid.solution)).toBeInTheDocument();
    cleanup();
    serve([hallOf(1)]);
    open("/puzzles/hall-of-fame?puzzle=hof-02");
    await submit();
    expect(screen.getByTestId(puzzlesTestid.solution)).toBeInTheDocument();
  });

  it("R8366001 a solve too fast to count says so", async () => {
    serve([hallOf(1)], solve({ counted: false, tooFast: true }));
    open("/puzzles/hall-of-fame?puzzle=hof-02");
    await submit();
    expect(screen.getByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Solve it again to keep it");
  });

  it("R8366001 a guest plays with no credential, and is told what an account keeps", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = serve([hallOf(0)], solve({ counted: false, solved: null }));
    open();
    expect(await screen.findByTestId(puzzlesTestid.signIn)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.hallSolved)).toBeNull();
    fireEvent.click(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-01")));
    await submit();
    expect(screen.getByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Sign in to keep your solves.");
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    expect(server.calls.every((call) => call.headers.authorization === undefined)).toBe(true);
    // #9339: the note's link leaves for sign-in without a page load.
    const link = within(screen.getByTestId(puzzlesTestid.resultNote)).getByRole("link", { name: "Sign in" });
    expect(link).toHaveAttribute("href", "/login");
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/login");
  });

  it("R9100000 after a Hall of Fame puzzle is solved, Back shows its mark, the count and the bars", async () => {
    serve([hallOf(4), hallOf(5)]);
    open();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-05")));
    await submit();
    await backToList();
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-05"))).toHaveAttribute("data-state", "solved");
    });
    expect(screen.getByTestId(puzzlesTestid.hallSolved)).toHaveTextContent("Solved: 5 of 20");
    expect(barValues()).toEqual([5, 5]);
  });

  it("R768000 leaving a Hall of Fame puzzle, by Leave or by Back, returns the list to where it was", async () => {
    serve([hallOf(4)]);
    open();
    /** The list's scrolling box: a new element each time the list is drawn again. */
    const box = (): HTMLElement => {
      const found = screen.getByTestId(puzzlesTestid.hallScreen).querySelector<HTMLElement>(".one-screen__body");
      if (found === null) throw new Error("the list has no scrolling box");
      return found;
    };

    const tile = await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-20"));
    box().scrollTop = 400;
    fireEvent.click(tile);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-20"))).toBeInTheDocument();
    expect(box().scrollTop).toBe(400);

    box().scrollTop = 250;
    fireEvent.click(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-20")));
    await screen.findByTestId(puzzlesTestid.leave);
    await pressBack();
    expect(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-20"))).toBeInTheDocument();
    expect(box().scrollTop).toBe(250);
  });

  it("R9100000 the board and its result stay while the hall is read again", async () => {
    let release: (reply: Reply) => void = () => {};
    const held = new Promise<Reply>((resolve) => {
      release = resolve;
    });
    const server = serve([hallOf(9), held], solve({ granted: [PROOF] }));
    const host = open();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-10")));
    const result = await submit();
    const kept = (): void => {
      expect(screen.getByTestId(puzzlesTestid.result)).toBe(result);
      expect(within(result).getByTestId(puzzlesTestid.hallEarned)).toHaveTextContent("Proof by Construction");
      expect(within(result).getByTestId(puzzlesTestid.solution)).toBeInTheDocument();
      expect(host.factory).toHaveBeenCalledTimes(1);
      expect(host.started()).toEqual(["hof-10"]);
    };
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/hall")).toHaveLength(2);
    });
    kept();
    release({ status: 200, body: hallOf(10) });
    await settle();
    kept();
  });

  it("R9100000 a failed second read leaves the board, and Back draws the old list", async () => {
    const server = serve([hallOf(4), refusal(500, "internal", "the hall is away")]);
    open();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-05")));
    const result = await submit();
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/hall")).toHaveLength(2);
    });
    await settle();
    expect(screen.getByTestId(puzzlesTestid.result)).toBe(result);
    expect(screen.queryByRole("alert")).toBeNull();
    await backToList();
    expect(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-05"))).toHaveAttribute("data-state", "unsolved");
    expect(screen.getByTestId(puzzlesTestid.hallSolved)).toHaveTextContent("Solved: 4 of 20");
    expect(screen.queryByTestId(puzzlesTestid.retry)).toBeNull();
  });

  it("R9100000 a guest's answered try reads nothing again", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = serve([hallOf(0)], solve({ counted: false, solved: null }));
    open();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.hallPuzzle("hof-01")));
    await submit();
    await settle();
    expect(server.to("GET", "/api/puzzles/hall")).toHaveLength(1);
  });

  it("R9713000 the Hall's button opens the next unsolved puzzle on the same engine, with nothing of the last one left", async () => {
    const before = marked(hallOf(8), [11], true);
    const after = marked(before, [10], true);
    const missed = solve({ verdict: { solved: false, reason: "judged" }, counted: false });
    serve([before, after], solve({ granted: [PROOF] }), false, [missed]);
    const host = open("/puzzles/hall-of-fame?puzzle=hof-10", puzzleHost([true, false]));
    const first = await submit();
    expect(within(first).getByTestId(puzzlesTestid.hallEarned)).toHaveTextContent("Proof by Construction");
    expect(within(first).getByTestId(puzzlesTestid.solution)).toBeInTheDocument();
    expect(screen.getByTestId(puzzlesTestid.next)).toHaveTextContent("Next puzzle");
    const board = screen.getByTestId(puzzlesTestid.board);

    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(board).toHaveAttribute("data-puzzle", "hof-12");
    });
    await settle();
    expect(window.location.search).toBe("?puzzle=hof-12");
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(host.started()).toEqual(["hof-10", "hof-12"]);
    expect(screen.getByRole("heading", { name: "Stand-in 12" })).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.hallEarned)).toBeNull();

    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
    });
    const second = await submit();
    expect(second).toHaveAttribute("data-solved", "false");
    expect(within(second).queryByTestId(puzzlesTestid.hallEarned)).toBeNull();
    expect(within(second).queryByTestId(puzzlesTestid.solution)).toBeNull();
  });

  it("R9713000 the last unsolved puzzle leads back to the hall of fame", async () => {
    serve([marked(hallOf(20), [5, 10], false), marked(hallOf(20), [5], false)]);
    open("/puzzles/hall-of-fame?puzzle=hof-10");
    await submit();
    const next = screen.getByTestId(puzzlesTestid.next);
    expect(next).toHaveTextContent("Back to the hall of fame");
    fireEvent.click(next);
    expect(await screen.findByTestId(puzzlesTestid.hallScreen)).toBeInTheDocument();
    expect(window.location.pathname + window.location.search).toBe("/puzzles/hall-of-fame");
  });

  it("R9713000 after going on, Leave and Back both return the list to where it was, with its new marks", async () => {
    serve([hallOf(4), hallOf(5), hallOf(5), hallOf(6)]);
    open();
    const box = (): HTMLElement => {
      const found = screen.getByTestId(puzzlesTestid.hallScreen).querySelector<HTMLElement>(".one-screen__body");
      if (found === null) throw new Error("the list has no scrolling box");
      return found;
    };
    const goOn = async (from: string, to: string, scrollTop: number): Promise<void> => {
      const tile = await screen.findByTestId(puzzlesTestid.hallPuzzle(from));
      box().scrollTop = scrollTop;
      fireEvent.click(tile);
      await submit();
      fireEvent.click(screen.getByTestId(puzzlesTestid.next));
      await waitFor(() => {
        expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", to);
      });
      await settle();
    };

    await goOn("hof-05", "hof-06", 400);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-05"))).toHaveAttribute("data-state", "solved");
    });
    expect(box().scrollTop).toBe(400);

    await goOn("hof-06", "hof-07", 250);
    await pressBack();
    expect(window.location.pathname + window.location.search).toBe("/puzzles/hall-of-fame");
    expect(screen.getByTestId(puzzlesTestid.hallPuzzle("hof-06"))).toHaveAttribute("data-state", "solved");
    expect(box().scrollTop).toBe(250);
  });
});
