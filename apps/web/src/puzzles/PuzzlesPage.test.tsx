// #8360: the Puzzles hub, Infinite and the Daily puzzle, with a stubbed server and a scripted host. R8360001: who plays
// and what a try sends; R8360002: a day still being made and the archive; R8360003: the solution, move by move. R9110000: leaving asks nothing.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import type { OwnBgPuzzles } from "../net/battlegroundsPuzzles.ts";
import { announceAccountChange } from "../net/gate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { UPDATE_RELOAD_KEY, reloadPage } from "../net/update.ts";
import { HISTORY_TURNS, pressBack } from "../test/history.ts";
import { settle } from "../test/settle.ts";
import { setReducedMotion } from "../test/setup.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import type { AttemptAnswer, OwnPuzzles } from "../net/puzzles.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { carriedVersions, catalogVersion } from "../wasm/index.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import {
  PICKED_TIERS,
  PUZZLE_ARCHIVE_DAYS,
  PUZZLE_DAILY_REREADS,
  PUZZLE_DAILY_REREAD_MS,
  PUZZLE_EXECUTION_MS,
  PUZZLE_GAME_KEY,
  PUZZLE_SUBMIT_BEAT_MS,
  PUZZLE_TIER_KEY,
  type PickedTier,
} from "./config.ts";
import { daysBefore } from "./DailyScreen.tsx";
import { expectHeld, expectShown, heldReply, lineIn } from "./test/heldLines.ts";
import { SUBMITTED_LOG, puzzleFixture, puzzleHost, type PuzzleHost } from "./test/host.ts";
import { loadPuzzleBoard } from "./boardChunk.ts";
import { puzzlesTestid } from "./testids.ts";
import { goalWords } from "./words.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()) }));
// jsdom's `location.reload` cannot be replaced, so R9308000's reload is watched through this seam.
vi.mock("../net/update.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), reloadPage: vi.fn() }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

const OWN: OwnPuzzles = {
  rating: 1040,
  rated: 3,
  battleRating: 1000,
  battleGames: 0,
  solved: { easy: 2, medium: 0, hard: 0 },
  dailies: { easy: 1, medium: 0, hard: 0 },
  rushBest: { easy: 0, medium: 0, hard: 0, mixed: 0 },
  streak: 2,
  hallSolved: 0,
};

function answered(over: Partial<AttemptAnswer> = {}): AttemptAnswer {
  return {
    verdict: { solved: true, reason: "judged" },
    rated: true,
    counted: true,
    tooFast: false,
    rating: { before: 1040, after: 1062 },
    puzzleRating: { before: 800, after: 779 },
    solved: OWN.solved,
    granted: [],
    ...over,
  };
}

const DAY = "2026-12-23";
const slot = (tier: "easy" | "medium" | "hard", state = "unattempted", made = true): unknown => ({
  tier,
  state,
  puzzle: made ? puzzleFixture(`daily-${tier}`, { tier }) : null,
});

/** The routes a test names, over an account's usual answers. */
function serve(own: Partial<Record<string, (call: Call) => Reply | Promise<Reply> | undefined>> = {}): StubServer {
  let served = 0;
  return stubServer((call) => {
    const mine = own[`${call.method} ${call.path}`]?.(call);
    if (mine !== undefined) return mine;
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody() };
      case "GET /api/puzzles/me":
        return { status: 200, body: OWN };
      case "GET /api/puzzles/next":
        served += 1;
        return { status: 200, body: { puzzle: puzzleFixture(`next-${String(served)}`), rating: OWN.rating } };
      case "GET /api/puzzles/daily":
        return { status: 200, body: { day: call.query.get("day") ?? DAY, puzzles: [slot("easy", "solved"), slot("medium", "failed"), slot("hard")] } };
      case "POST /api/puzzles/attempts":
        return { status: 200, body: answered() };
      default:
        return undefined;
    }
  });
}

function open(path: string, host: PuzzleHost = puzzleHost()): PuzzleHost {
  at(path);
  render(<PuzzlesPage hostFactory={host.factory} />);
  return host;
}

/** The armed host's one move that ends no puzzle: its unit at the enemy hero. */
async function attack(): Promise<void> {
  fireEvent.click(await screen.findByTestId(testid.card("u1")));
  fireEvent.click(screen.getByTestId(testid.hero("opponent")));
}

/** Both of the board's Undo and Reset are pressable, or neither is. */
async function rewinds(on: boolean): Promise<void> {
  await waitFor(() => {
    for (const id of [puzzlesTestid.undo, puzzlesTestid.reset]) expect((screen.getByTestId(id) as HTMLButtonElement).disabled).toBe(!on);
  });
}

/** Waits for a Submit that can be pressed: between two puzzles the finished board stays, taking none. */
async function submit(): Promise<HTMLElement> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
  });
  fireEvent.click(screen.getByTestId(testid.endTurn));
  return screen.findByTestId(puzzlesTestid.result);
}

// R9337000: the board is a chunk of its own; in before a test waits for one, as it is behind the menu in a browser.
// So are the engine and its versions, which their first readers would otherwise load inside a test's wait.
beforeAll(async () => {
  catalogVersion();
  carriedVersions();
  await loadPuzzleBoard();
});

beforeEach(() => {
  // No execution (R9269003) holds a solved try's dialog back.
  setReducedMotion(true);
  window.localStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  signIn();
  announceAccountChange();
});

afterEach(() => {
  setReducedMotion(false);
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  at("/");
});

describe("the hub", () => {
  it("shows each card, the picker, the rating, the streak and the day's marks", async () => {
    serve();
    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.rating)).toHaveTextContent("1,040");
    expect(screen.getByTestId(puzzlesTestid.streak)).toHaveTextContent("2 days");
    for (const card of [puzzlesTestid.infinite, puzzlesTestid.rush, puzzlesTestid.daily, puzzlesTestid.hall, puzzlesTestid.leaderboards]) expect(screen.getByTestId(card)).toBeEnabled();
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.daily)).toHaveTextContent("1 of 3 solved");
    });
    fireEvent.click(screen.getByTestId(puzzlesTestid.tier("hard")));
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    expect(window.location.pathname + window.location.search).toBe("/puzzles/infinite?tier=hard");
  });

  it("R9987000 R9987002 each card's second line is a number of the player's or a rule, and the Daily puzzle's tag says when it resets", async () => {
    vi.spyOn(Date, "now").mockReturnValue(Date.UTC(2026, 11, 30, 15, 48));
    serve({ "GET /api/puzzles/me": () => ({ status: 200, body: { ...OWN, hallSolved: 4 } }) });
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.rating);
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.daily)).toHaveTextContent(/^Daily puzzle\d of 3 solvedResets in 8h 12m$/u);
    });
    expect(screen.getByTestId(puzzlesTestid.infinite)).toHaveTextContent(/^InfiniteYour rating: 1,040$/u);
    expect(screen.getByTestId(puzzlesTestid.rush)).toHaveTextContent(/^Puzzle Rush3 strikes and it ends$/u);
    expect(screen.getByTestId(puzzlesTestid.hall)).toHaveTextContent(/^Puzzle hall of fameSolved: 4$/u);
    expect(screen.getByTestId(puzzlesTestid.leaderboards)).toHaveTextContent(/^Leaderboards$/u);
  });

  it("#9339 a guest's hub line links Sign in to the sign-in page", async () => {
    window.localStorage.clear();
    announceAccountChange();
    serve();
    open("/puzzles");
    const link = await screen.findByRole("link", { name: "Sign in" });
    expect(link.closest("p")).toHaveTextContent("Sign in to keep a puzzle rating.");
    expect(link).toHaveAttribute("href", "/login");
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/login");
  });

  it("#9339 a signed-in player's hub and result hold no sign-in link", async () => {
    serve();
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.rating);
    expect(screen.queryByTestId(puzzlesTestid.signIn)).toBeNull();
    cleanup();
    open("/puzzles/infinite");
    const result = await submit();
    await waitFor(() => {
      expect(result).toHaveAttribute("data-sent", "answered");
    });
    expect(screen.queryByTestId(puzzlesTestid.signIn)).toBeNull();
  });
});

describe("R9218000 the player's numbers arriving after the screen", () => {
  const PICKED = PICKED_TIERS.length;

  it("R9218000 the hub holds the rating, the streak and both cards' notes until they arrive", async () => {
    const own = heldReply();
    const daily = heldReply();
    serve({ "GET /api/puzzles/me": () => own.reply, "GET /api/puzzles/daily": () => daily.reply });
    open("/puzzles");
    const hub = await screen.findByTestId(puzzlesTestid.hub);
    const rating = lineIn(screen.getByTestId(puzzlesTestid.infinite), ".plaque__line");
    const streak = lineIn(hub, ".puzzles-own");
    const today = lineIn(screen.getByTestId(puzzlesTestid.daily), ".plaque__line");
    const hall = lineIn(screen.getByTestId(puzzlesTestid.hall), ".plaque__line");
    const lines = [rating, streak, today, hall];
    const beside = lines.map((line) => line.parentElement?.children.length);
    for (const line of lines) expectHeld(line);
    for (const value of [puzzlesTestid.rating, puzzlesTestid.streak]) expect(screen.queryByTestId(value)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.daily)).not.toHaveAccessibleName(/solved/u);

    own.release({ status: 200, body: { ...OWN, hallSolved: 4 } });
    daily.release({ status: 200, body: { day: DAY, puzzles: [slot("easy", "solved"), slot("medium", "failed"), slot("hard")] } });
    expect(await screen.findByTestId(puzzlesTestid.rating)).toHaveTextContent("1,040");
    expect(screen.getByTestId(puzzlesTestid.streak)).toHaveTextContent("2 days");
    await waitFor(() => {
      expectShown(today);
    });
    for (const line of lines) expectShown(line);
    expect(today).toHaveTextContent(`1 of ${String(PICKED)} solved`);
    expect(hall).toHaveTextContent("Solved: 4");
    expect(screen.getByTestId(puzzlesTestid.rating), "filled where it stood").toBe(rating);
    expect(lines.map((line) => line.parentElement?.children.length)).toEqual(beside);
  });

  it("R9218000 the Daily puzzle shows a skeleton, and holds the streak's line", async () => {
    const own = heldReply();
    const daily = heldReply();
    serve({ "GET /api/puzzles/me": () => own.reply, "GET /api/puzzles/daily": () => daily.reply });
    open("/puzzles/daily");
    const page = await screen.findByTestId(puzzlesTestid.dailyScreen);
    const loading = within(page).getByTestId(puzzlesTestid.loading);
    expectSkeleton(loading, "rows");
    expect(loading).toHaveTextContent("Loading the day's puzzles…");
    const streak = lineIn(page, ".puzzles-held");
    const beside = streak.parentElement?.children.length;
    expectHeld(streak);
    expect(screen.queryByTestId(puzzlesTestid.dailyStreak)).toBeNull();

    daily.release({ status: 200, body: { day: DAY, puzzles: [slot("easy"), slot("medium"), slot("hard")] } });
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("hard"))).toBeEnabled();
    expect(within(page).queryByTestId(puzzlesTestid.loading)).toBeNull();
    expectHeld(streak);
    own.release({ status: 200, body: OWN });
    expect(await screen.findByTestId(puzzlesTestid.dailyStreak), "filled where it stood").toBe(streak);
    expectShown(streak);
    expect(streak).toHaveTextContent("2 days");
    expect(streak.parentElement?.children).toHaveLength(beside ?? 0);
  });

  it("R9218000 a failed read of the player's numbers leaves the hub's and the Daily puzzle's lines held", async () => {
    const down = (): Reply => refusal(500, "internal", "down");
    const server = serve({ "GET /api/puzzles/me": down, "GET /api/puzzles/daily": down });
    open("/puzzles");
    const hub = await screen.findByTestId(puzzlesTestid.hub);
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/me")).toHaveLength(1);
    });
    await settle();
    const lines = [
      lineIn(hub, ".puzzles-own"),
      lineIn(screen.getByTestId(puzzlesTestid.infinite), ".plaque__line"),
      lineIn(screen.getByTestId(puzzlesTestid.daily), ".plaque__line"),
      lineIn(screen.getByTestId(puzzlesTestid.hall), ".plaque__line"),
    ];
    for (const line of lines) expectHeld(line);
    for (const value of [puzzlesTestid.rating, puzzlesTestid.streak]) expect(screen.queryByTestId(value)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    cleanup();

    const again = serve({ "GET /api/puzzles/me": down });
    open("/puzzles/daily");
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("hard"))).toBeEnabled();
    await waitFor(() => {
      expect(again.to("GET", "/api/puzzles/me")).toHaveLength(1);
    });
    await settle();
    expectHeld(lineIn(screen.getByTestId(puzzlesTestid.dailyScreen), ".puzzles-held"));
    expect(screen.queryByTestId(puzzlesTestid.dailyStreak)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("R9218000 a guest's hub and Daily puzzle hold no line", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = serve();
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/daily")).toHaveLength(1);
    });
    await settle();
    expect(document.querySelector(".puzzles-held, .puzzles-own")).toBeNull();
    cleanup();

    open("/puzzles/daily");
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("hard"))).toBeEnabled();
    expect(document.querySelector(".puzzles-held")).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.dailyStreak)).toBeNull();
    expect(server.to("GET", "/api/puzzles/me")).toHaveLength(0);
  });

  it("R9218000 a held line keeps its room", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "puzzles.css"), "utf8");
    expect(/\.puzzles-held\s*\{([^}]*)\}/u.exec(css)?.[1]?.trim()).toBe("visibility: hidden;");
  });
});

describe("the difficulty the hub opens on", () => {
  const shown = (): PickedTier[] => PICKED_TIERS.filter((tier) => screen.getByTestId(puzzlesTestid.tier(tier)).getAttribute("aria-pressed") === "true");
  const asked = (server: StubServer): (string | null | undefined)[] => server.to("GET", "/api/puzzles/next").map((call) => call.query.get("tier"));

  it("R9113000 the hub opens on the difficulty last picked there", async () => {
    const server = serve();
    open("/puzzles");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.tier("hard")));
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    await screen.findByTestId(puzzlesTestid.board);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    await screen.findByTestId(puzzlesTestid.hub);
    expect(shown()).toEqual(["hard"]);
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    await waitFor(() => {
      expect(asked(server)).toEqual(["hard", "hard"]);
    });
  });

  it("R9113000 a difficulty picked on Infinite's own switch is the one the hub shows", async () => {
    const server = serve({ "GET /api/puzzles/next": () => refusal(503, "unavailable", "none") });
    open("/puzzles");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.infinite));
    await screen.findByTestId(puzzlesTestid.noPuzzle);
    fireEvent.click(screen.getByTestId(puzzlesTestid.tier("medium")));
    await waitFor(() => {
      expect(asked(server)).toEqual(["easy", "medium"]);
    });
    await pressBack();
    expect(await screen.findByTestId(puzzlesTestid.hub)).toBeInTheDocument();
    expect(shown()).toEqual(["medium"]);
  });

  it("R9113000 a first visit, a blocked storage and an unknown stored value each show Easy", async () => {
    serve();
    const opensOnEasy = async (): Promise<void> => {
      open("/puzzles");
      await screen.findByTestId(puzzlesTestid.hub);
      expect(shown()).toEqual(["easy"]);
      cleanup();
    };
    await opensOnEasy();
    for (const stored of ["{not json", '{"tier":"mixed"}', '{"tier":"hallOfFame"}', '"hard"', "{}"]) {
      window.localStorage.setItem(PUZZLE_TIER_KEY, stored);
      await opensOnEasy();
    }
    window.localStorage.setItem(PUZZLE_TIER_KEY, JSON.stringify({ tier: "hard" }));
    for (const method of ["getItem", "setItem"] as const) {
      vi.spyOn(Storage.prototype, method).mockImplementation(() => {
        throw new Error("blocked");
      });
    }
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    expect(shown()).toEqual(["easy"]);
    // A refused write leaves the switch working for as long as the page is open.
    fireEvent.click(screen.getByTestId(puzzlesTestid.tier("hard")));
    expect(shown()).toEqual(["hard"]);
  });

  it("R9113000 an address's difficulty wins over the stored one, and is not kept", async () => {
    window.localStorage.setItem(PUZZLE_TIER_KEY, JSON.stringify({ tier: "hard" }));
    const server = serve();
    for (const path of ["/puzzles/infinite?tier=medium", "/puzzles/infinite"]) {
      open(path);
      await screen.findByTestId(puzzlesTestid.board);
      cleanup();
    }
    expect(asked(server)).toEqual(["medium", "easy"]);
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    expect(shown()).toEqual(["hard"]);
  });
});

describe("#9714 the hub's difficulty switch", () => {
  it("#9714 the hub's difficulty switch is in Infinite's list item and no other", async () => {
    serve();
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    const groups = screen.getAllByRole("group", { name: "Difficulty" });
    expect(groups).toHaveLength(1);
    const infinite = screen.getByTestId(puzzlesTestid.infinite);
    const item = infinite.closest("li");
    expect(item).not.toBeNull();
    expect(item?.contains(groups[0] ?? null)).toBe(true);
    expect(infinite.contains(groups[0] ?? null)).toBe(false);
  });

  it("#9714 the difficulty switch shows its label on the hub and on Infinite's page, in both languages", async () => {
    serve({ "GET /api/puzzles/next": () => refusal(503, "unavailable", "none") });
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    expect(screen.getByText("Difficulty")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Difficulty" })).toBeInTheDocument();
    cleanup();
    clearReadCache();
    open("/puzzles/infinite");
    expect(await screen.findByTestId(puzzlesTestid.noPuzzle)).toBeInTheDocument();
    expect(screen.getByText("Difficulty")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Difficulty" })).toBeInTheDocument();
    cleanup();
    clearReadCache();
    await setLocale("zh-CN");
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.hub);
    expect(screen.getByText("难度")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "难度" })).toBeInTheDocument();
    cleanup();
    clearReadCache();
    open("/puzzles/infinite");
    expect(await screen.findByTestId(puzzlesTestid.noPuzzle)).toBeInTheDocument();
    expect(screen.getByText("难度")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "难度" })).toBeInTheDocument();
  });
});

describe("the puzzle on the board", () => {
  it.each<[PuzzleGoal, RegExp]>([
    [{ kind: "lethal" }, /Defeat the enemy hero.*If your hero dies, you lose/u],
    [{ kind: "win" }, /Win the game.*any way to win counts/u],
    [{ kind: "clearBoard" }, /Destroy every enemy Unit.*If your hero dies, you lose/u],
    [{ kind: "clearAll" }, /Total destruction.*on either side.*yours too.*If your hero dies, you lose/u],
    [{ kind: "mirror" }, /Match the enemy's board.*lane by lane/u],
    [{ kind: "reachHealth", n: 27 }, /Reach 27 Health.*27 Health or more/u],
    [{ kind: "survive" }, /Survive the enemy's next turn.*plays no cards/u],
  ])("R9689005 draws the goal %j on its placard, and End turn as Submit", async (goal, words) => {
    serve({ "GET /api/puzzles/next": () => ({ status: 200, body: { puzzle: puzzleFixture("goal", { goal }), rating: 1000 } }) });
    open("/puzzles/infinite");
    const placard = await screen.findByTestId(puzzlesTestid.goal);
    expect(placard).toHaveTextContent(words);
    expect(placard).toHaveAccessibleName("Goal");
    expect(placard.querySelector(".goal-placard__title")).toHaveTextContent(goalWords(goal).title);
    expect(screen.getByTestId(testid.endTurn)).toHaveTextContent("Submit");
  });

  it("R8360001 an account's Submit sends the judged log once, and shows the server's verdict and the rating's move", async () => {
    const server = serve();
    const host = open("/puzzles/infinite?tier=medium");
    await screen.findByTestId(puzzlesTestid.board);
    expect(server.to("GET", "/api/puzzles/next")[0]?.query.get("tier")).toBe("medium");
    const result = await submit();
    expect(result).toHaveAttribute("data-solved", "true");
    expect(await screen.findByTestId(puzzlesTestid.resultRating)).toHaveTextContent("1,040 to 1,062 (+22)");
    const sent = server.to("POST", "/api/puzzles/attempts");
    expect(sent).toHaveLength(1);
    expect(sent[0]?.body).toEqual({ puzzleId: "next-1", mode: "infinite", log: SUBMITTED_LOG, clientMs: expect.any(Number) as number });
    expect(sent[0]?.headers.authorization).toBe("Bearer e2e-token");
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1", "next-2"]);
    });
    expect(host.factory, "one worker plays them all").toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
  });

  it("R8360001 a failed try is tried again from the opening, and its second try says it moves no rating", async () => {
    let tries = 0;
    serve({
      "POST /api/puzzles/attempts": () => {
        tries += 1;
        return {
          status: 200,
          body: tries === 1 ? answered({ verdict: { solved: false, reason: "judged" }, counted: false, rating: { before: 1040, after: 1020 } }) : answered({ rated: false, rating: null, puzzleRating: null }),
        };
      },
    });
    const host = open("/puzzles/infinite", puzzleHost([false, true]));
    const failed = await submit();
    expect(failed).toHaveAttribute("data-solved", "false");
    expect(await screen.findByTestId(puzzlesTestid.resultRating)).toHaveTextContent("(-20)");
    fireEvent.click(screen.getByTestId(puzzlesTestid.again));
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
    expect(host.count("reset")).toBe(1);
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Only your first try");
  });

  it("R9269002 a board that Submit solves submits itself, once, and takes no other move meanwhile", async () => {
    const server = serve();
    const host = open("/puzzles/infinite", puzzleHost([], 0, false, true));
    fireEvent.click(await screen.findByTestId(testid.endTurn));
    expect(host.acts(), "a press while it submits itself is dropped").toEqual([]);
    expect(await screen.findByTestId(puzzlesTestid.result, {}, { timeout: PUZZLE_SUBMIT_BEAT_MS * 5 })).toHaveAttribute("data-solved", "true");
    expect(host.acts()).toEqual([{ type: "endTurn" }]);
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
  });

  it("R9269003 a solved Submit plays its execution before its result, and an unsolved one waits for nothing", async () => {
    setReducedMotion(false);
    const verdicts = [false, true];
    serve({
      "POST /api/puzzles/attempts": () => ({ status: 200, body: answered({ verdict: { solved: verdicts.shift() ?? true, reason: "judged" } }) }),
    });
    open("/puzzles/infinite", puzzleHost([...verdicts]));
    expect(await submit()).toHaveAttribute("data-solved", "false");
    expect(document.querySelector('[data-fx="result"]')).toBeNull();
    fireEvent.click(screen.getByTestId(puzzlesTestid.again));
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    fireEvent.click(screen.getByTestId(testid.endTurn));
    await act(() => vi.advanceTimersByTimeAsync(PUZZLE_EXECUTION_MS - 1));
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    // The execution starts once the board has settled after the press, so the wait ends a little later than it lasts.
    await act(() => vi.advanceTimersByTimeAsync(PUZZLE_EXECUTION_MS));
    expect(screen.getByTestId(puzzlesTestid.result)).toHaveAttribute("data-solved", "true");
  });

  it("Undo and Reset go to the machine", async () => {
    serve();
    const host = open("/puzzles/infinite", puzzleHost([], 0, true));
    await attack();
    await rewinds(true);
    fireEvent.click(screen.getByTestId(puzzlesTestid.undo));
    await rewinds(false);
    await attack();
    await rewinds(true);
    fireEvent.click(screen.getByTestId(puzzlesTestid.reset));
    await waitFor(() => {
      expect([host.count("undo"), host.count("reset")]).toEqual([1, 1]);
    });
  });

  it("R8355001 Undo and Reset are off at the opening, on after an accepted move, and off again once it is taken back", async () => {
    serve();
    const host = open("/puzzles/infinite", puzzleHost([], 0, true));
    await screen.findByTestId(puzzlesTestid.board);
    await rewinds(false);
    host.refuseNext("that unit cannot attack");
    await attack();
    expect(await screen.findByTestId("action-error")).toHaveTextContent("that unit cannot attack");
    await rewinds(false);
    await attack();
    await rewinds(true);
    fireEvent.click(screen.getByTestId(puzzlesTestid.undo));
    await rewinds(false);
    await attack();
    await rewinds(true);
    fireEvent.click(screen.getByTestId(puzzlesTestid.reset));
    await rewinds(false);
  });

  it("R8355001 both stay on after a Submit that missed", async () => {
    serve({ "POST /api/puzzles/attempts": () => ({ status: 200, body: answered({ verdict: { solved: false, reason: "judged" } }) }) });
    open("/puzzles/infinite", puzzleHost([false]));
    expect(await submit()).toHaveAttribute("data-solved", "false");
    await rewinds(true);
  });

  it("R8360001 a try that never arrived is sent again as it was", async () => {
    let reached = false;
    const server = serve({
      "POST /api/puzzles/attempts": () => (reached ? undefined : refusal(500, "internal", "down")),
    });
    open("/puzzles/infinite");
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.resultResend));
    reached = true;
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(2);
    });
    const [first, second] = server.to("POST", "/api/puzzles/attempts");
    expect(second?.body).toEqual(first?.body);
  });

  it("R9529000 a try sent again carries its first send's key, and a new try another", async () => {
    let reached = false;
    const server = serve({
      "POST /api/puzzles/attempts": () => (reached ? undefined : refusal(500, "internal", "down")),
    });
    open("/puzzles/infinite");
    const sent = (): Call[] => server.to("POST", "/api/puzzles/attempts");
    await submit();
    const resend = await screen.findByTestId(puzzlesTestid.resultResend);
    reached = true;
    fireEvent.click(resend);
    expect(await screen.findByTestId(puzzlesTestid.resultRating)).toHaveTextContent("1,040 to 1,062 (+22)");
    fireEvent.click(screen.getByTestId(puzzlesTestid.again));
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
    await submit();
    await waitFor(() => {
      expect(sent()).toHaveLength(3);
    });
    const [first, again, next] = sent().map((call) => call.headers["idempotency-key"]);
    expect(first).toMatch(/^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/);
    expect(again).toBe(first);
    expect(next).toBeDefined();
    expect(next).not.toBe(first);
  });

  it("R9529000 a guest's try sends no key", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = serve();
    open("/puzzles/infinite");
    await submit();
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
    });
    expect(server.to("POST", "/api/puzzles/attempts")[0]?.headers).not.toHaveProperty("idempotency-key");
  });

  it("R8360001 a guest plays with no credential, sees the browser's verdict and is offered no solution", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = serve({
      "POST /api/puzzles/attempts": () => ({ status: 200, body: answered({ verdict: { solved: false, reason: "judged" }, rated: false, counted: false, rating: null, puzzleRating: null, solved: null }) }),
    });
    open("/puzzles/infinite", puzzleHost([false]));
    await screen.findByTestId(testid.endTurn);
    // #9339: nothing to leave by while the try is in play.
    expect(screen.queryByTestId(puzzlesTestid.signIn)).toBeNull();
    const result = await submit();
    expect(result).toHaveAttribute("data-solved", "false");
    expect(screen.getByTestId(puzzlesTestid.resultNote)).toHaveTextContent("Sign in to keep a puzzle rating.");
    await waitFor(() => {
      expect(result).toHaveAttribute("data-sent", "answered");
    });
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    expect(server.calls.every((call) => call.headers.authorization === undefined)).toBe(true);
    // #9339: the note's link leaves for sign-in without a page load.
    const link = within(screen.getByTestId(puzzlesTestid.resultNote)).getByRole("link", { name: "Sign in" });
    expect(link).toHaveAttribute("href", "/login");
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/login");
  });

  it("R8360003 the solution is played from the opening a move at a time, and is no try", async () => {
    const line = [
      { type: "attack", attackerId: "u1", targetId: "hero-p2", playerId: "p1", nonce: "h0" },
      { type: "endTurn", playerId: "p1", nonce: "h1" },
    ];
    const server = serve({
      "GET /api/puzzles/next-1/solution": () => ({ status: 200, body: { puzzleId: "next-1", log: line, finalHash: "h" } }),
    });
    const host = open("/puzzles/infinite");
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solution));
    const step = await screen.findByTestId(puzzlesTestid.solutionStep);
    expect(host.count("reset")).toBe(1);
    const before = host.acts().length;
    fireEvent.click(step);
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.solution)).toHaveTextContent("move 1 of 2");
    });
    // The machine's log holds the solution's move, which is not the player's to take back.
    await rewinds(false);
    fireEvent.click(step);
    await waitFor(() => {
      expect(host.acts().slice(before)).toEqual([{ type: "attack", attackerId: "u1", targetId: "hero-p2" }, { type: "endTurn" }]);
    });
    expect(screen.getByTestId(puzzlesTestid.solution)).toHaveTextContent("move 2 of 2");
    expect(step).toBeDisabled();
    expect(host.count("puzzleReport")).toBe(1);
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
    fireEvent.click(screen.getByTestId(puzzlesTestid.solutionDone));
    await waitFor(() => {
      expect(host.count("reset")).toBe(2);
    });
    expect(screen.queryByTestId(puzzlesTestid.solutionStep)).toBeNull();
    await rewinds(false);
  });

  it("says when no puzzle of the tier is ready, and when the puzzle stopped", async () => {
    let ready = false;
    serve({ "GET /api/puzzles/next": () => (ready ? undefined : refusal(503, "unavailable", "none")) });
    open("/puzzles/infinite?tier=hard", puzzleHost([], 1));
    expect(await screen.findByTestId(puzzlesTestid.noPuzzle)).toBeInTheDocument();
    ready = true;
    fireEvent.click(screen.getByTestId(puzzlesTestid.retry));
    expect(await screen.findByTestId(puzzlesTestid.failed)).toHaveTextContent("could not be built");
    fireEvent.click(screen.getByTestId(puzzlesTestid.retry));
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
  });
});

describe("between two puzzles", () => {
  it("Next puzzle in Infinite keeps the board until the next one is ready", async () => {
    serve();
    const host = open("/puzzles/infinite");
    await submit();
    const board = screen.getByTestId(puzzlesTestid.board);
    const release = host.hold("start");
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1", "next-2"]);
    });
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(board).toHaveAttribute("data-puzzle", "next-1");
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.loading)).toBeNull();
    expect(screen.getByTestId(testid.endTurn)).toBeDisabled();
    release();
    await waitFor(() => {
      expect(board).toHaveAttribute("data-puzzle", "next-2");
    });
    expect(await submit()).toHaveAttribute("data-solved", "true");
    expect(host.acts().filter((action) => action.type === "endTurn")).toHaveLength(2);
  });

  it("the first puzzle shows the setup screen", async () => {
    serve();
    const host = puzzleHost();
    const release = host.hold("start");
    open("/puzzles/infinite", host);
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1"]);
    });
    expect(screen.getByTestId(puzzlesTestid.loading)).toHaveTextContent("Setting up the puzzle");
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    release();
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "next-1");
  });

  it("a next puzzle that fails to start shows the failure, and Try again the setup screen", async () => {
    serve();
    const host = open("/puzzles/infinite");
    await submit();
    host.failNext("start", "the puzzle could not be built");
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.failed)).toHaveTextContent("could not be built");
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    const release = host.hold("start");
    fireEvent.click(screen.getByTestId(puzzlesTestid.retry));
    expect(await screen.findByTestId(puzzlesTestid.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    release();
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "next-2");
  });
});

describe("the Daily puzzle", () => {
  it("shows the day's marks and the streak, plays a tier as a daily and comes back to the day", async () => {
    const server = serve();
    open("/puzzles/daily");
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("easy"))).toHaveAttribute("data-state", "solved");
    expect(screen.getByTestId(puzzlesTestid.dailyTier("medium"))).toHaveAttribute("data-state", "failed");
    expect(await screen.findByTestId(puzzlesTestid.dailyStreak)).toHaveTextContent("2 days");
    fireEvent.click(screen.getByTestId(puzzlesTestid.dailyTier("hard")));
    await submit();
    expect(server.to("POST", "/api/puzzles/attempts")[0]?.body).toMatchObject({ puzzleId: "daily-hard", mode: "daily" });
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.dailyScreen)).toBeInTheDocument();
    expect(window.location.pathname + window.location.search).toBe("/puzzles/daily");
  });

  it("R9032000 after a Daily puzzle is answered, Back shows its new mark and the streak", async () => {
    let solved = false;
    serve({
      "GET /api/puzzles/me": () => ({ status: 200, body: { ...OWN, streak: solved ? 3 : OWN.streak } }),
      "GET /api/puzzles/daily": () => ({ status: 200, body: { day: DAY, puzzles: [slot("easy"), slot("medium"), slot("hard", solved ? "solved" : "unattempted")] } }),
      "POST /api/puzzles/attempts": () => {
        solved = true;
        return { status: 200, body: answered() };
      },
    });
    open("/puzzles/daily");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyTier("hard")));
    const result = await submit();
    await waitFor(() => {
      expect(result).toHaveAttribute("data-sent", "answered");
    });
    await pressBack();
    expect(screen.queryByTestId(puzzlesTestid.result), "the first Back closes the result").toBeNull();
    await pressBack();
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.dailyTier("hard"))).toHaveAttribute("data-state", "solved");
    });
    expect(screen.getByTestId(puzzlesTestid.dailyStreak)).toHaveTextContent("3 days");
  });

  it("R9032000 the puzzle on the board stays while the day is read again", async () => {
    let rolled = false;
    const nextDay = ["easy", "medium", "hard"].map((tier) => ({ tier, state: "unattempted", puzzle: puzzleFixture(`next-day-${tier}`) }));
    const server = serve({
      "GET /api/puzzles/daily": () => (rolled ? { status: 200, body: { day: "2026-12-24", puzzles: nextDay } } : undefined),
      "POST /api/puzzles/attempts": () => {
        rolled = true;
        return { status: 200, body: answered() };
      },
    });
    open("/puzzles/daily");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyTier("hard")));
    const result = await submit();
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/daily")).toHaveLength(2);
    });
    await settle({ macrotasks: HISTORY_TURNS });
    expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "daily-hard");
    expect(screen.getByTestId(puzzlesTestid.result)).toBe(result);
    await pressBack();
    await pressBack();
    expect(await screen.findByTestId(puzzlesTestid.dailyPast(DAY)), "the archive counts back from the new day").toBeInTheDocument();
    fireEvent.click(screen.getByTestId(puzzlesTestid.dailyTier("hard")));
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "next-day-hard");
  });

  it("R8360002 the archive lists the days before today, says a past day is unrated and one with no puzzles has none", async () => {
    serve({
      "GET /api/puzzles/daily": (call) => (call.query.get("day") === "2026-12-21" ? refusal(404, "not_found", "none that day") : undefined),
      "POST /api/puzzles/attempts": () => ({ status: 200, body: answered({ rated: false, rating: null, puzzleRating: null }) }),
    });
    open("/puzzles/daily");
    await screen.findByTestId(puzzlesTestid.dailyTier("easy"));
    expect(daysBefore("2026-03-02", 3)).toEqual(["2026-03-01", "2026-02-28", "2026-02-27"]);
    const days = daysBefore(DAY, PUZZLE_ARCHIVE_DAYS);
    expect(days[0]).toBe("2026-12-22");
    for (const day of days) expect(screen.getByTestId(puzzlesTestid.dailyPast(day))).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(puzzlesTestid.dailyPast("2026-12-21")));
    expect(await screen.findByTestId(puzzlesTestid.dailyNone)).toHaveTextContent("No Daily puzzle was made that day, so there is none to play.");
    fireEvent.click(screen.getByTestId(puzzlesTestid.dailyPast("2026-12-22")));
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyTier("easy")));
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.resultNote)).toHaveTextContent("This puzzle moves no rating");
  });

  it("R9217000 the past day that is open is the one day button on", async () => {
    serve();
    open("/puzzles/daily");
    await screen.findByTestId(puzzlesTestid.dailyTier("easy"));
    const days = daysBefore(DAY, PUZZLE_ARCHIVE_DAYS);
    const lit = (): string[] =>
      days.filter((day) => {
        const button = screen.getByTestId(puzzlesTestid.dailyPast(day));
        expect(button).toHaveClass("button-secondary", "button-toggle");
        return button.getAttribute("aria-pressed") === "true";
      });
    expect(lit()).toEqual([]);
    for (const day of ["2026-12-22", "2026-12-20"]) {
      fireEvent.click(screen.getByTestId(puzzlesTestid.dailyPast(day)));
      await waitFor(() => expect(lit()).toEqual([day]));
    }
  });

  it("R8360002 a puzzle still being made is asked for again until it is, and only so many times", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let made = false;
    const server = serve({
      "GET /api/puzzles/daily": () => ({ status: 200, body: { day: DAY, puzzles: [slot("easy"), slot("medium"), slot("hard", "unattempted", made)] } }),
    });
    open("/puzzles/daily");
    const hard = await screen.findByTestId(puzzlesTestid.dailyTier("hard"));
    expect(hard).toBeDisabled();
    for (let reads = 0; reads < PUZZLE_DAILY_REREADS + 3; reads += 1) {
      await act(() => vi.advanceTimersByTimeAsync(PUZZLE_DAILY_REREAD_MS));
    }
    expect(server.to("GET", "/api/puzzles/daily")).toHaveLength(PUZZLE_DAILY_REREADS + 1);
    expect(screen.getByTestId(puzzlesTestid.dailyTier("hard"))).toHaveTextContent("Come back later");
    made = true;
    cleanup();
    open("/puzzles/daily");
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.dailyTier("hard"))).toBeEnabled();
    });
  });
});

describe("R9713000 going on from a Daily result", () => {
  type Marks = Partial<Record<PickedTier, "solved" | "failed" | "unmade">>;

  /** A day as `marks` has it, any day asked for, whose tiers are marked solved as an account answers them. */
  function day(marks: Marks = {}): StubServer {
    const solved = new Set<string>();
    return serve({
      "GET /api/puzzles/daily": (call) => ({
        status: 200,
        body: {
          day: call.query.get("day") ?? DAY,
          puzzles: PICKED_TIERS.map((tier) => {
            const mark = marks[tier];
            if (mark === "unmade") return slot(tier, "unattempted", false);
            return slot(tier, call.headers.authorization !== undefined && solved.has(`daily-${tier}`) ? "solved" : (mark ?? "unattempted"));
          }),
        },
      }),
      "POST /api/puzzles/attempts": (call) => {
        solved.add((call.body as { puzzleId: string }).puzzleId);
        return { status: 200, body: answered() };
      },
    });
  }

  /** Answers the puzzle on the board, and returns its result's onward button. */
  async function answer(): Promise<HTMLElement> {
    const result = await submit();
    await waitFor(() => {
      expect(result).toHaveAttribute("data-sent", "answered");
    });
    await settle();
    return screen.getByTestId(puzzlesTestid.next);
  }

  async function onBoard(tier: PickedTier): Promise<void> {
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", `daily-${tier}`);
    });
  }

  const address = (): string => window.location.pathname + window.location.search;

  it("R9713000 after Easy the result's button opens Medium on the same board, and one Back reaches the marked list", async () => {
    day();
    const host = open("/puzzles/daily");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyTier("easy")));
    const next = await answer();
    expect(next).toHaveTextContent("Next puzzle");
    const board = screen.getByTestId(puzzlesTestid.board);
    fireEvent.click(next);
    await onBoard("medium");
    expect(address()).toBe("/puzzles/daily?tier=medium");
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();

    fireEvent.click(await answer());
    await onBoard("hard");
    await settle({ macrotasks: HISTORY_TURNS });
    expect(host.started()).toEqual(["daily-easy", "daily-medium", "daily-hard"]);
    await pressBack();
    expect(address()).toBe("/puzzles/daily");
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("easy"))).toHaveAttribute("data-state", "solved");
    expect(screen.getByTestId(puzzlesTestid.dailyTier("medium"))).toHaveAttribute("data-state", "solved");
    expect(screen.getByTestId(puzzlesTestid.dailyTier("hard"))).toHaveAttribute("data-state", "unattempted");
  });

  it.each<[string, Marks]>([
    ["solved", { medium: "solved" }],
    ["missed", { medium: "failed" }],
    ["still being made", { medium: "unmade" }],
  ])("R9713000 a tier %s is skipped", async (_why, marks) => {
    day(marks);
    open("/puzzles/daily?tier=easy");
    const next = await answer();
    expect(next).toHaveTextContent("Next puzzle");
    fireEvent.click(next);
    await onBoard("hard");
    expect(address()).toBe("/puzzles/daily?tier=hard");
  });

  it("R9713000 with every later tier tried the result leads back to the list", async () => {
    day({ medium: "failed", hard: "solved" });
    open("/puzzles/daily?tier=easy");
    const next = await answer();
    expect(next).toHaveTextContent("Back to the day's puzzles");
    fireEvent.click(next);
    expect(await screen.findByTestId(puzzlesTestid.dailyScreen)).toBeInTheDocument();
    expect(address()).toBe("/puzzles/daily");
  });

  it("R9713000 a past day goes on within that day, and its last tier leads back to its list", async () => {
    day();
    open("/puzzles/daily?day=2026-12-22&tier=medium");
    fireEvent.click(await answer());
    await onBoard("hard");
    expect(address()).toBe("/puzzles/daily?day=2026-12-22&tier=hard");
    const last = await answer();
    expect(last, "Easy is still to try, and is not gone back to").toHaveTextContent("Back to the day's puzzles");
    fireEvent.click(last);
    expect(await screen.findByTestId(puzzlesTestid.dailyScreen)).toBeInTheDocument();
    expect(address()).toBe("/puzzles/daily?day=2026-12-22");
  });

  it("R9713000 a guest goes through the day once and then back to the list", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = day();
    const host = open("/puzzles/daily");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyTier("easy")));
    for (const tier of ["medium", "hard"] as const) {
      const next = await answer();
      expect(next).toHaveTextContent("Next puzzle");
      fireEvent.click(next);
      await onBoard(tier);
    }
    const last = await answer();
    expect(last).toHaveTextContent("Back to the day's puzzles");
    expect(host.started()).toEqual(["daily-easy", "daily-medium", "daily-hard"]);
    expect(server.to("GET", "/api/puzzles/daily")).toHaveLength(1);
    fireEvent.click(last);
    expect(await screen.findByTestId(puzzlesTestid.dailyScreen)).toBeInTheDocument();
    for (const tier of PICKED_TIERS) expect(screen.getByTestId(puzzlesTestid.dailyTier(tier))).toHaveAttribute("data-state", "unattempted");
  });
});

describe("R9110000 leaving a puzzle with nothing to lose", () => {
  it.each([
    ["Infinite", "/puzzles/infinite", "/puzzles"],
    ["Daily", "/puzzles/daily?tier=hard", "/puzzles/daily"],
  ])("the %s puzzle asks nothing", async (_mode, path, back) => {
    serve();
    open(path);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(screen.queryByTestId(puzzlesTestid.leaveDialog)).toBeNull();
    expect(window.location.pathname + window.location.search).toBe(back);
  });
});

/** A one-move solution: the scripted host ends the game on it, as it does on a Submit. */
const LINE = [{ type: "endTurn", playerId: "p1", nonce: "h0" }];

const solutionOf = (puzzleId: string): Reply => ({ status: 200, body: { puzzleId, log: LINE, finalHash: "h" } });

/** A solution route that answers only when the test does, one resolver a request. */
function heldSolution(): { route: () => Promise<Reply>; asked: ((reply: Reply) => void)[] } {
  const asked: ((reply: Reply) => void)[] = [];
  return {
    asked,
    route: () =>
      new Promise<Reply>((resolve) => {
        asked.push(resolve);
      }),
  };
}

/** Past the result's own 0 ms wait, so a result that is not there was not merely not there yet. */
const pastTheResultTimer = (): Promise<void> => settle({ macrotasks: HISTORY_TURNS });

async function tryAgain(): Promise<void> {
  fireEvent.click(screen.getByTestId(puzzlesTestid.again));
  await waitFor(() => {
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
  });
}

describe("a puzzle's result", () => {
  it("R8360003 a solution that did not load says so inside the result, and is asked for again", async () => {
    const solution = heldSolution();
    const server = serve({ "GET /api/puzzles/next-1/solution": solution.route });
    open("/puzzles/infinite");
    const result = await submit();
    const button = await screen.findByTestId(puzzlesTestid.solution);
    fireEvent.click(button);
    await waitFor(() => {
      expect(solution.asked).toHaveLength(1);
    });
    solution.asked[0]?.(refusal(500, "internal", "down"));
    expect(await within(result).findByRole("alert")).toHaveTextContent("The solution didn't load");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(button).toBeEnabled();
    fireEvent.click(button);
    expect(within(result).queryByRole("alert"), "asking again drops the last failure").toBeNull();
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/next-1/solution")).toHaveLength(2);
    });
    solution.asked[1]?.(solutionOf("next-1"));
    expect(await screen.findByTestId(puzzlesTestid.solutionStep)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("R8360003 one press asks for the solution once, and the button waits for the answer", async () => {
    const solution = heldSolution();
    const server = serve({ "GET /api/puzzles/next-1/solution": solution.route });
    open("/puzzles/infinite");
    await submit();
    const button = await screen.findByTestId(puzzlesTestid.solution);
    fireEvent.click(button);
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("aria-busy", "true");
    fireEvent.click(button);
    fireEvent.click(button);
    await pastTheResultTimer();
    expect(server.to("GET", "/api/puzzles/next-1/solution")).toHaveLength(1);
    solution.asked[0]?.(solutionOf("next-1"));
    expect(await screen.findByTestId(puzzlesTestid.solutionStep)).toBeInTheDocument();
  });

  it("R8360003 a solution's failure stays with its puzzle", async () => {
    const solution = heldSolution();
    serve({ "GET /api/puzzles/next-1/solution": solution.route });
    const host = open("/puzzles/infinite");
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solution));
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1", "next-2"]);
    });
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
    const result = await submit();
    const button = await screen.findByTestId(puzzlesTestid.solution);
    expect(button, "the last puzzle's request does not hold this one's").toBeEnabled();
    solution.asked[0]?.(refusal(500, "internal", "down"));
    await pastTheResultTimer();
    expect(within(result).queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(button).toBeEnabled();
  });

  it("R8360001 a second try's result waits for its own report", async () => {
    let tries = 0;
    serve({
      "POST /api/puzzles/attempts": () => {
        tries += 1;
        return { status: 200, body: tries === 1 ? answered({ verdict: { solved: false, reason: "judged" }, counted: false }) : answered() };
      },
    });
    const host = open("/puzzles/infinite", puzzleHost([false, true]));
    expect(await submit()).toHaveAttribute("data-solved", "false");
    await tryAgain();
    const release = host.hold("puzzleReport");
    const drawn: (string | null)[] = [];
    const watch = new MutationObserver(() => {
      const result = screen.queryByTestId(puzzlesTestid.result);
      if (result !== null) drawn.push(result.getAttribute("data-solved"));
    });
    watch.observe(document.body, { subtree: true, childList: true, attributes: true });
    fireEvent.click(screen.getByTestId(testid.endTurn));
    await waitFor(() => {
      expect(host.count("puzzleReport")).toBe(2);
    });
    await pastTheResultTimer();
    expect(screen.queryByTestId(puzzlesTestid.result), "no result on the last try's verdict").toBeNull();
    release();
    expect(await screen.findByTestId(puzzlesTestid.result)).toHaveAttribute("data-solved", "true");
    watch.disconnect();
    expect(new Set(drawn)).toEqual(new Set(["true"]));
  });

  it("R8360001 a try undone while its report is out is still sent, once, and shows no result", async () => {
    const server = serve();
    const host = open("/puzzles/infinite", puzzleHost([false]));
    await screen.findByTestId(puzzlesTestid.board);
    const release = host.hold("puzzleReport");
    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
    });
    fireEvent.click(screen.getByTestId(testid.endTurn));
    await waitFor(() => {
      expect(host.count("puzzleReport")).toBe(1);
    });
    fireEvent.click(screen.getByTestId(puzzlesTestid.undo));
    release();
    await rewinds(false);
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
    });
    expect(server.to("POST", "/api/puzzles/attempts")[0]?.body).toMatchObject({ puzzleId: "next-1", log: SUBMITTED_LOG });
    await pastTheResultTimer();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
  });

  it("R8360001 a try whose report is out as the solution arrives is still sent, once", async () => {
    const solution = heldSolution();
    const server = serve({ "GET /api/puzzles/next-1/solution": solution.route });
    const host = open("/puzzles/infinite", puzzleHost([false, false]));
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solution));
    await tryAgain();
    const release = host.hold("puzzleReport");
    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
    });
    fireEvent.click(screen.getByTestId(testid.endTurn));
    await waitFor(() => {
      expect(host.count("puzzleReport")).toBe(2);
    });
    solution.asked[0]?.(solutionOf("next-1"));
    await settle();
    release();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solutionStep));
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(2);
    });
    // The solution's own finished board is no try, while it is shown or once it is put away.
    fireEvent.click(screen.getByTestId(puzzlesTestid.solutionDone));
    await pastTheResultTimer();
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(2);
    expect(host.count("puzzleReport")).toBe(2);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
  });

  it("R8360001 a report that lands after the next puzzle is dealt is not sent as that puzzle's", async () => {
    let deal: () => void = () => undefined;
    let reads = 0;
    const server = serve({
      "GET /api/puzzles/next": () => {
        reads += 1;
        const reply: Reply = { status: 200, body: { puzzle: puzzleFixture(`next-${String(reads)}`), rating: OWN.rating } };
        return reads === 1 ? reply : new Promise<Reply>((resolve) => (deal = () => resolve(reply)));
      },
    });
    const host = open("/puzzles/infinite", puzzleHost([false, false]));
    await submit();
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(reads).toBe(2);
    });
    // The next puzzle is still on its way, so the board takes another try of this one.
    await tryAgain();
    const release = host.hold("puzzleReport");
    fireEvent.click(screen.getByTestId(testid.endTurn));
    await waitFor(() => {
      expect(host.count("puzzleReport")).toBe(2);
    });
    deal();
    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).toBeDisabled();
    });
    await settle();
    release();
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1", "next-2"]);
    });
    await pastTheResultTimer();
    expect(server.to("POST", "/api/puzzles/attempts").map(({ body }) => (body as { puzzleId: string }).puzzleId)).toEqual(["next-1"]);
  });

  it("R8360003 Play it yourself opens no result while the reset is out, and sends no try", async () => {
    const server = serve({ "GET /api/puzzles/next-1/solution": () => solutionOf("next-1") });
    const host = open("/puzzles/infinite");
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solution));
    const step = await screen.findByTestId(puzzlesTestid.solutionStep);
    const before = host.acts().length;
    fireEvent.click(step);
    await waitFor(() => {
      expect(host.acts().slice(before)).toEqual([{ type: "endTurn" }]);
    });
    // The solution's finished board settles while it is still the solution's.
    await pastTheResultTimer();
    await pastTheResultTimer();
    const release = host.hold("reset");
    fireEvent.click(screen.getByTestId(puzzlesTestid.solutionDone));
    await pastTheResultTimer();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    release();
    await pastTheResultTimer();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
  });

  it("R8360001 a report that failed leaves the board's notice and no result", async () => {
    const server = serve();
    const host = open("/puzzles/infinite", puzzleHost([false]));
    await submit();
    await tryAgain();
    host.failNext("puzzleReport", "the judge stopped");
    fireEvent.click(screen.getByTestId(testid.endTurn));
    expect(await screen.findByRole("alert")).toHaveTextContent("The puzzle's result couldn't be read: the judge stopped");
    await pastTheResultTimer();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(server.to("POST", "/api/puzzles/attempts")).toHaveLength(1);
  });
});


describe("R9308000 a puzzle newer than the page", () => {
  const RUNNING = "/assets/index-old.js";
  const DEPLOYED = "/assets/index-new.js";
  /** A version no build carries. */
  const UNCARRIED = "v99.0.0";
  const reloaded = vi.mocked(reloadPage);
  let script: HTMLScriptElement;

  beforeEach(() => {
    reloaded.mockClear();
    window.sessionStorage.clear();
    script = document.createElement("script");
    script.type = "module";
    script.src = RUNNING;
    document.head.append(script);
  });

  afterEach(() => {
    script.remove();
    window.sessionStorage.clear();
  });

  const deployed = (entry: string) => ({ "GET /version.json": (): Reply => ({ status: 200, body: { entry } }) });
  const next = (id: string, catalog: string): Reply => ({ status: 200, body: { puzzle: puzzleFixture(id, { catalogVersion: catalog }), rating: OWN.rating } });
  const address = (): string => window.location.pathname + window.location.search;

  it("R9308000 a puzzle newer than the page shows the update notice and reloads once, at the same address", async () => {
    const server = serve({ ...deployed(DEPLOYED), "GET /api/puzzles/next": () => next("newer", UNCARRIED) });
    const host = open("/puzzles/infinite?tier=medium");
    expect(await screen.findByTestId(puzzlesTestid.updating)).toHaveTextContent("JackiOh was just updated. Loading the new version…");
    await settle({ macrotasks: HISTORY_TURNS });
    expect(reloaded).toHaveBeenCalledTimes(1);
    expect(address()).toBe("/puzzles/infinite?tier=medium");
    expect(server.to("GET", "/version.json")).toHaveLength(1);
    expect(host.started()).toEqual([]);
    expect(screen.queryByTestId(puzzlesTestid.retry)).toBeNull();
  });

  it.each([
    ["with no newer build", RUNNING, null],
    ["after one reload for it", DEPLOYED, DEPLOYED],
  ])("R9308000 %s, the screen offers Reload and Leave and does not loop", async (_when, entry, reloadedFor) => {
    if (reloadedFor !== null) window.sessionStorage.setItem(UPDATE_RELOAD_KEY, reloadedFor);
    serve({ ...deployed(entry), "GET /api/puzzles/next": () => next("newer", UNCARRIED) });
    const host = open("/puzzles/infinite");
    expect(await screen.findByTestId(puzzlesTestid.outdated)).toHaveTextContent("This puzzle needs a newer version of the game.");
    await settle({ macrotasks: HISTORY_TURNS });
    expect(reloaded).not.toHaveBeenCalled();
    expect(screen.queryByTestId(puzzlesTestid.retry)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.failed)).toBeNull();
    expect(host.started()).toEqual([]);
    fireEvent.click(screen.getByTestId(puzzlesTestid.outdatedReload));
    expect(reloaded).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    expect(await screen.findByTestId(puzzlesTestid.hub)).toBeInTheDocument();
  });

  it("R9308000 Infinite's next puzzle newer than the page replaces the held board with the notice", async () => {
    let served = 0;
    serve({
      ...deployed(DEPLOYED),
      "GET /api/puzzles/next": () => {
        served += 1;
        return next(`next-${String(served)}`, served === 1 ? catalogVersion() : UNCARRIED);
      },
    });
    const host = open("/puzzles/infinite");
    await submit();
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.updating)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    expect(reloaded).toHaveBeenCalledTimes(1);
    expect(host.started()).toEqual(["next-1"]);
  });

  it("R9308000 leaving while the deployed version is read reloads nothing", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    let served = 0;
    const server = serve({
      "GET /version.json": () =>
        new Promise<Reply>((resolve) => {
          answer = resolve;
        }),
      "GET /api/puzzles/next": () => {
        served += 1;
        return next(`next-${String(served)}`, served === 1 ? catalogVersion() : UNCARRIED);
      },
    });
    open("/puzzles/infinite");
    await submit();
    fireEvent.click(screen.getByTestId(puzzlesTestid.next));
    await waitFor(() => {
      expect(server.to("GET", "/version.json")).toHaveLength(1);
    });
    // The finished board stays while the version is read, and Leave works on it.
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    expect(await screen.findByTestId(puzzlesTestid.hub)).toBeInTheDocument();
    answer({ status: 200, body: { entry: DEPLOYED } });
    await settle({ macrotasks: HISTORY_TURNS });
    expect(reloaded).not.toHaveBeenCalled();
    expect(window.sessionStorage.getItem(UPDATE_RELOAD_KEY)).toBeNull();
  });

  it("R9308000 a puzzle of the build's own or a carried version starts with no request for the version", async () => {
    const carried = carriedVersions().at(-1);
    expect(carried).toBeDefined();
    for (const catalog of [catalogVersion(), carried as string]) {
      const server = serve({ "GET /api/puzzles/next": () => next("carried", catalog) });
      const host = open("/puzzles/infinite");
      expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "carried");
      expect(host.started()).toEqual(["carried"]);
      expect(server.to("GET", "/version.json")).toHaveLength(0);
      cleanup();
      clearReadCache();
    }
  });
});

describe("R9974001 Battlegrounds' puzzles beside the card game's", () => {
  const BASE = "/api/battlegrounds/puzzles";
  const OWN_BG: OwnBgPuzzles = { rating: 1210, rated: 4, solved: OWN.solved, dailies: OWN.dailies, streak: 5, hallSolved: 7 };
  const here = (): string => window.location.pathname + window.location.search;
  const bgSlot = (tier: PickedTier, state: string): unknown => ({ tier, state, puzzle: { id: `bg-${tier}`, tier, rating: 900, puzzle: {} } });
  const opened = (own: Parameters<typeof serve>[0] = {}): StubServer =>
    serve({
      "GET /api/auth/me": () => ({ status: 200, body: meBody({ battlegroundsOpen: true }) }),
      [`GET ${BASE}/me`]: () => ({ status: 200, body: OWN_BG }),
      [`GET ${BASE}/daily`]: (call) => ({
        status: 200,
        body: { day: call.query.get("day") ?? DAY, puzzles: [bgSlot("easy", "solved"), bgSlot("medium", "solved"), bgSlot("hard", "failed")] },
      }),
      [`GET ${BASE}/next`]: () => refusal(503, "unavailable", "none"),
      ...own,
    });
  afterEach(() => {
    // Before the mode is unknown again, or the page would ask after it.
    cleanup();
    noteBattlegroundsOpen(null);
  });
  const side = (game: "cards" | "battlegrounds"): HTMLElement => screen.getByTestId(puzzlesTestid.side(game));

  it("R9974001 shows both games' rating, streak and marks, and keeps the choice on the device", async () => {
    opened();
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.side("battlegrounds"));
    await waitFor(() => {
      expect(side("cards")).toHaveTextContent(/^Card gameRating 1,040Streak: 2 daysToday: 1 of 3 solved$/u);
      expect(side("battlegrounds")).toHaveTextContent(/^BattlegroundsRating 1,210Streak: 5 daysToday: 2 of 3 solved$/u);
    });
    expect(side("cards")).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(puzzlesTestid.rush)).toBeEnabled();

    fireEvent.click(side("battlegrounds"));
    expect(side("battlegrounds")).toHaveAttribute("aria-pressed", "true");
    expect(side("cards")).toHaveAttribute("aria-pressed", "false");
    for (const only of [puzzlesTestid.rush, puzzlesTestid.leaderboards]) expect(screen.queryByTestId(only), only).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.rating)).toHaveTextContent("1,210");
    expect(JSON.parse(window.localStorage.getItem(PUZZLE_GAME_KEY) ?? "")).toEqual({ game: "battlegrounds" });
    cleanup();

    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.side("battlegrounds"))).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    expect(here()).toBe("/puzzles/infinite?game=battlegrounds&tier=easy");
  });

  it("R9975002 each side's Hall of Fame says how many of its own puzzles are solved, and opens them", async () => {
    opened();
    open("/puzzles");
    await screen.findByTestId(puzzlesTestid.side("battlegrounds"));
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.hall)).toHaveTextContent(`Solved: ${String(OWN.hallSolved)}`);
    });
    fireEvent.click(side("battlegrounds"));
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.hall)).toHaveTextContent("Solved: 7");
    });
    fireEvent.click(screen.getByTestId(puzzlesTestid.hall));
    expect(here()).toBe("/puzzles/hall-of-fame?game=battlegrounds");
  });

  it("R9974001 an address that names Battlegrounds opens its side, and Back from its puzzles names it again", async () => {
    opened();
    open("/puzzles?game=battlegrounds");
    expect(await screen.findByTestId(puzzlesTestid.side("battlegrounds"))).toHaveAttribute("aria-pressed", "true");
    for (const mode of [puzzlesTestid.infinite, puzzlesTestid.daily]) {
      fireEvent.click(screen.getByTestId(mode));
      fireEvent.click(await screen.findByTestId("nav-back"));
      expect(here()).toBe("/puzzles?game=battlegrounds");
      expect(await screen.findByTestId(puzzlesTestid.side("battlegrounds"))).toHaveAttribute("aria-pressed", "true");
    }
    expect(window.localStorage.getItem(PUZZLE_GAME_KEY), "a link is no press").toBeNull();
    fireEvent.click(side("cards"));
    expect(side("cards")).toHaveAttribute("aria-pressed", "true");
    expect(here()).toBe("/puzzles");
  });

  it("R9974001 is today's hub, with no Battlegrounds request, where the mode is closed", async () => {
    window.localStorage.setItem(PUZZLE_GAME_KEY, JSON.stringify({ game: "battlegrounds" }));
    const server = serve();
    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.streak)).toHaveTextContent("2 days");
    expect(screen.queryByTestId(puzzlesTestid.side("battlegrounds"))).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.rush)).toBeEnabled();
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    expect(here()).toBe("/puzzles/infinite?tier=easy");
    cleanup();

    open("/puzzles/daily?game=battlegrounds");
    expect(await screen.findByTestId(puzzlesTestid.dailyTier("hard"))).toBeEnabled();
    expect(server.calls.filter(({ path }) => path.startsWith(BASE))).toEqual([]);
  });

  it("R9974001 a guest's two sides name the games alone and ask for no numbers", async () => {
    window.localStorage.clear();
    announceAccountChange();
    const server = opened({ "GET /api/battlegrounds/constants": () => ({ status: 200, body: { open: true } }) });
    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.side("battlegrounds"))).toHaveTextContent(/^Battlegrounds$/u);
    expect(side("cards")).toHaveTextContent(/^Card game$/u);
    expect(server.calls.filter(({ path }) => path.startsWith(BASE))).toEqual([]);
  });

  it("R9974001 a Battlegrounds address keeps its game through the tiers, the days and Next", async () => {
    const server = opened();
    open("/puzzles/infinite?game=battlegrounds&tier=easy");
    await screen.findByTestId(puzzlesTestid.noPuzzle);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Battlegrounds: Infinite puzzles");
    fireEvent.click(screen.getByTestId(puzzlesTestid.tier("hard")));
    expect(here()).toBe("/puzzles/infinite?game=battlegrounds&tier=hard");
    await waitFor(() => {
      expect(server.to("GET", `${BASE}/next`).at(-1)?.query.get("tier")).toBe("hard");
    });
    cleanup();

    open("/puzzles/daily?game=battlegrounds");
    const hard = await screen.findByTestId(puzzlesTestid.dailyTier("hard"));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Battlegrounds: Daily puzzle");
    expect(screen.getByTestId(puzzlesTestid.dailyStreak)).toHaveTextContent("5 days");
    const [past] = daysBefore(DAY, 1);
    fireEvent.click(screen.getByTestId(puzzlesTestid.dailyPast(past ?? "")));
    expect(here()).toBe(`/puzzles/daily?game=battlegrounds&day=${past ?? ""}`);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.dailyToday));
    expect(hard.isConnected || (await screen.findByTestId(puzzlesTestid.dailyTier("hard"))).isConnected).toBe(true);
    expect(server.calls.filter(({ path }) => path.startsWith("/api/puzzles"))).toEqual([]);
  });
});
