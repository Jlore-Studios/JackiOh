// #8360, R8360003: the hub, Infinite and the Daily puzzle, on a stubbed server and a scripted worker.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { formatDay, resetLocaleForTests } from "../i18n/i18n.ts";
import type { DailyPuzzles, DailyState, PuzzleStanding } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { PRACTICE_PACING_FAST } from "../practice/config.ts";
import { puzzleHost, puzzleOf, type PuzzleHostScript } from "../test/puzzleHost.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Handler, type Reply, type StubServer } from "../test/stubServer.ts";
import { PUZZLE_ARCHIVE_DAYS } from "./config.ts";
import { dayBefore, utcDay } from "./days.ts";
import PuzzlesPage from "./PuzzlesPage.tsx";
import {
  puzzleArchiveDayTestid,
  puzzleDailyMarkTestid,
  puzzleDailyTestid,
  puzzleDailyTierTestid,
  puzzlesTestid,
  puzzleTestid,
  puzzleTierTestid,
} from "./testids.ts";

const TODAY = utcDay(Date.now());
const YESTERDAY = dayBefore(TODAY, 1);

const STANDING: PuzzleStanding = {
  rating: 1234,
  rated: 9,
  solved: { easy: 5, medium: 1, hard: 0 },
  dailies: { easy: 3, medium: 0, hard: 0 },
  streak: 3,
  rushBest: { easy: 0, medium: 0, hard: 0, mixed: 0 },
  battleRating: 1000,
  battleGames: 0,
};

/** The day's three: `easy` as given, Medium tried, and Hard not made. */
function daily(day = TODAY, easy: DailyState = "unattempted"): DailyPuzzles {
  return {
    day,
    puzzles: [
      { tier: "easy", puzzle: puzzleOf(`${day}-easy`), state: easy },
      { tier: "medium", puzzle: puzzleOf(`${day}-medium`, { kind: "survive" }, { tier: "medium", rating: 1210 }), state: "failed" },
      { tier: "hard", puzzle: null, state: "unattempted" },
    ],
  };
}

type Routes = Partial<Record<"next" | "daily" | "standing" | "attempt" | "me", (call: Call) => Reply>>;

function routes(over: Routes = {}): Handler {
  let served = 0;
  return (call) => {
    const { method, path } = call;
    if (path === "/api/auth/me") return over.me?.(call) ?? { status: 200, body: meBody() };
    if (path === "/api/puzzles/me") return over.standing?.(call) ?? { status: 200, body: STANDING };
    if (path === "/api/puzzles/daily") return over.daily?.(call) ?? { status: 200, body: daily(call.query.get("day") ?? TODAY) };
    if (path === "/api/puzzles/next") {
      served += 1;
      return over.next?.(call) ?? { status: 200, body: { puzzle: puzzleOf(`next-${String(served)}`), rating: 1234 } };
    }
    if (method === "POST" && path === "/api/puzzles/attempts") {
      return (
        over.attempt?.(call) ?? {
          status: 200,
          body: {
            verdict: { solved: true, reason: "yes" },
            rated: true,
            counted: true,
            tooFast: false,
            rating: { before: 1234, after: 1240 },
            puzzleRating: null,
            solved: null,
          },
        }
      );
    }
    return undefined;
  };
}

let server: StubServer;

function open(path: string, over: Routes = {}, host: PuzzleHostScript = puzzleHost()): PuzzleHostScript {
  at(path);
  server = stubServer(routes(over));
  render(<PuzzlesPage hostFactory={host.factory} pacing={PRACTICE_PACING_FAST} />);
  return host;
}

function here(): string {
  return window.location.pathname + window.location.search;
}

async function submit(): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
  });
  fireEvent.click(screen.getByTestId(testid.endTurn));
}

beforeEach(() => {
  signIn();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  clearReadCache();
  resetLocaleForTests();
});

describe("R8360003 the hub", () => {
  it("R8360003 draws the three modes, the two pages to come, the picker, the rating and the streak", async () => {
    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.rating)).toHaveTextContent("1,234");
    expect(screen.getByTestId(puzzlesTestid.streak)).toHaveTextContent("Daily streak: 3 days");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Puzzles");
    expect(screen.getByTestId(puzzlesTestid.infinite)).toHaveAttribute("href", "/puzzles/infinite?tier=easy");
    expect(screen.getByTestId(puzzlesTestid.daily)).toHaveAttribute("href", "/puzzles/daily");
    for (const coming of [puzzlesTestid.rush, puzzlesTestid.hallOfFame, puzzlesTestid.leaderboards]) {
      const card = screen.getByTestId(coming);
      expect(card).toHaveTextContent("Coming soon");
      expect(card.closest("a, button"), coming).toBeNull();
    }
    // Hard is not made yet, so the day counts the two there are.
    expect(await screen.findByTestId(puzzlesTestid.dailyState)).toHaveTextContent("Today: 0 of 2 solved");
  });

  it("R8360003 the picked difficulty is Infinite's, kept in the address", async () => {
    open("/puzzles?tier=medium");
    await screen.findByTestId(puzzlesTestid.rating);
    expect(screen.getByTestId(puzzleTierTestid("medium"))).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(puzzleTierTestid("hard")));
    expect(here()).toBe("/puzzles?tier=hard");
    fireEvent.click(screen.getByTestId(puzzlesTestid.infinite));
    expect(here()).toBe("/puzzles/infinite?tier=hard");
  });

  it("R8360003 a guest is asked to sign in, and the hub spends none of their puzzles", async () => {
    window.localStorage.clear();
    open("/puzzles");
    expect(await screen.findByTestId(puzzlesTestid.signIn)).toHaveTextContent("Sign in to keep a rating");
    expect(screen.queryByTestId(puzzlesTestid.rating)).toBeNull();
    expect(server.calls.filter(({ path }) => path.startsWith("/api/puzzles"))).toEqual([]);
  });

  it("R8360003 a rating that didn't load says so, and Try again reads it", async () => {
    let failed = false;
    open("/puzzles", {
      standing: () => {
        if (failed) return { status: 200, body: STANDING };
        failed = true;
        return refusal(500, "internal", "boom");
      },
    });
    const notice = await screen.findByTestId(puzzlesTestid.ratingFailed);
    expect(notice).toHaveTextContent("Your puzzle rating didn't load.");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByTestId(puzzlesTestid.rating)).toHaveTextContent("1,234");
  });
});

describe("R8360003 Infinite", () => {
  it("R8360003 plays the server's puzzle of the tier, and Next puzzle asks for another", async () => {
    const host = open("/puzzles/infinite?tier=easy");
    await screen.findByTestId(puzzleTestid.screen);
    expect(host.started()).toEqual(["next-1"]);
    const [asked] = server.to("GET", "/api/puzzles/next");
    expect(asked?.query.get("tier")).toBe("easy");
    expect(asked?.headers.authorization).toBeDefined();
    await submit();
    fireEvent.click(await screen.findByTestId(puzzleTestid.next));
    await waitFor(() => {
      expect(host.started()).toEqual(["next-1", "next-2"]);
    });
  });

  it("R8356004 a guest, and an account still pending, ask with no credential", async () => {
    const host = open("/puzzles/infinite", { me: () => ({ status: 200, body: meBody({ profile: { id: "p", status: "pending" } }) }) });
    await screen.findByTestId(puzzleTestid.screen);
    expect(server.to("GET", "/api/puzzles/next")[0]?.headers.authorization).toBeUndefined();
    await submit();
    expect(await screen.findByTestId(puzzleTestid.guest)).toBeInTheDocument();
    expect(server.to("POST", "/api/puzzles/attempts")).toEqual([]);
    expect(host.started()).toEqual(["next-1"]);
  });

  it("R8360003 a tier with no puzzle ready says so and offers the others", async () => {
    open("/puzzles/infinite?tier=hard", {
      next: ({ query }) =>
        query.get("tier") === "hard"
          ? refusal(503, "unavailable", "no puzzle is ready in that tier; try again soon")
          : { status: 200, body: { puzzle: puzzleOf("an-easy-one"), rating: 1000 } },
    });
    expect(await screen.findByTestId(puzzleTestid.none)).toHaveTextContent("No Hard puzzle is ready just now.");
    fireEvent.click(screen.getByTestId(puzzleTierTestid("easy")));
    expect(await screen.findByTestId(puzzleTestid.screen)).toBeInTheDocument();
    expect(here()).toBe("/puzzles/infinite?tier=easy");
  });

  it("R8360003 a puzzle that didn't load offers Try again", async () => {
    let failed = false;
    open("/puzzles/infinite", {
      next: () => {
        if (failed) return { status: 200, body: { puzzle: puzzleOf("after"), rating: 1000 } };
        failed = true;
        return refusal(500, "internal", "boom");
      },
    });
    expect(await screen.findByTestId(puzzleTestid.failed)).toHaveTextContent("The puzzle didn't load.");
    fireEvent.click(screen.getByTestId(puzzleTestid.retry));
    expect(await screen.findByTestId(puzzleTestid.screen)).toBeInTheDocument();
  });
});

describe("R8360003 the Daily puzzle", () => {
  it("R8360003 shows the day's three with their marks, the streak and the archive", async () => {
    open("/puzzles/daily", { daily: () => ({ status: 200, body: daily(TODAY, "solved") }) });
    const easy = await screen.findByTestId(puzzleDailyTierTestid("easy"));
    expect(within(easy).getByTestId(puzzleDailyMarkTestid("easy", "solved"))).toHaveTextContent("Solved");
    expect(easy).toHaveTextContent("Defeat the enemy hero this turn.");
    expect(easy).toHaveTextContent("Rated 812");
    expect(screen.getByTestId(puzzleDailyMarkTestid("medium", "failed"))).toHaveTextContent("Not solved yet");
    const hard = screen.getByTestId(puzzleDailyTierTestid("hard"));
    expect(within(hard).getByTestId(puzzleDailyMarkTestid("hard", "making"))).toHaveTextContent("Still being made");
    expect(within(hard).queryByRole("button")).toBeNull();
    expect(screen.getByTestId(puzzleDailyTestid.streak)).toHaveTextContent("Daily streak: 3 days");
    expect(screen.getByTestId(puzzleDailyTestid.nextIn)).toHaveTextContent("New puzzles in");

    const archive = screen.getByTestId(puzzleDailyTestid.archive);
    expect(within(archive).getAllByRole("link")).toHaveLength(PUZZLE_ARCHIVE_DAYS);
    expect(screen.getByTestId(puzzleArchiveDayTestid(YESTERDAY))).toHaveTextContent(formatDay(YESTERDAY));
    expect(screen.getByTestId(puzzleDailyTestid.newer)).toBeDisabled();
    fireEvent.click(screen.getByTestId(puzzleDailyTestid.older));
    expect(screen.queryByTestId(puzzleArchiveDayTestid(YESTERDAY))).toBeNull();
    expect(screen.getByTestId(puzzleArchiveDayTestid(dayBefore(TODAY, PUZZLE_ARCHIVE_DAYS + 1)))).toBeInTheDocument();
  });

  it("R8360003 a solve in time reads the marks again, and offers the next one unsolved", async () => {
    let solved = false;
    open("/puzzles/daily", {
      daily: () => ({ status: 200, body: daily(TODAY, solved ? "solved" : "unattempted") }),
      attempt: ({ body }) => {
        solved = true;
        expect(body).toMatchObject({ puzzleId: `${TODAY}-easy`, mode: "daily" });
        return {
          status: 200,
          body: { verdict: { solved: true, reason: "yes" }, rated: true, counted: true, tooFast: false, rating: { before: 1234, after: 1240 }, puzzleRating: null, solved: null },
        };
      },
    });
    fireEvent.click(within(await screen.findByTestId(puzzleDailyTierTestid("easy"))).getByRole("button"));
    expect(here()).toBe("/puzzles/daily?tier=easy");
    await screen.findByTestId(puzzleTestid.screen);
    await submit();
    expect(await screen.findByTestId(puzzleTestid.next)).toHaveTextContent("Play the Medium puzzle");
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/daily")).toHaveLength(2);
    });
    fireEvent.click(screen.getByTestId(puzzleTestid.resultLeave));
    expect(await screen.findByTestId(puzzleDailyMarkTestid("easy", "solved"))).toBeInTheDocument();
  });

  it("R8360003 a past day is played for no rating, its missing tier never made", async () => {
    open(`/puzzles/daily?day=${YESTERDAY}`, {
      attempt: () => ({
        status: 200,
        body: { verdict: { solved: true, reason: "yes" }, rated: false, counted: true, tooFast: false, rating: null, puzzleRating: null, solved: null },
      }),
    });
    expect(await screen.findByTestId(puzzleDailyMarkTestid("hard", "missing"))).toHaveTextContent("None was made that day.");
    expect(server.to("GET", "/api/puzzles/daily")[0]?.query.get("day")).toBe(YESTERDAY);
    expect(screen.getByTestId(puzzleArchiveDayTestid(YESTERDAY))).toHaveAttribute("aria-current", "page");
    expect(screen.queryByTestId(puzzleDailyTestid.nextIn)).toBeNull();
    fireEvent.click(within(screen.getByTestId(puzzleDailyTierTestid("easy"))).getByRole("button"));
    expect(here()).toBe(`/puzzles/daily?day=${YESTERDAY}&tier=easy`);
    await screen.findByTestId(puzzleTestid.screen);
    await submit();
    expect(await screen.findByTestId(puzzleTestid.note)).toHaveTextContent("A past Daily puzzle doesn't move your rating.");
  });

  it("R8357002 a past day nobody opened has no puzzles", async () => {
    open(`/puzzles/daily?day=${YESTERDAY}`, { daily: () => refusal(404, "not_found", "no Daily puzzle was made that day") });
    expect(await screen.findByTestId(puzzleDailyTestid.none)).toHaveTextContent("Nobody played that day");
  });

  it("R8360003 a guest's day has no marks and no streak, and asks them to sign in", async () => {
    window.localStorage.clear();
    open("/puzzles/daily");
    await screen.findByTestId(puzzleDailyTierTestid("easy"));
    expect(screen.queryByTestId(puzzleDailyMarkTestid("easy", "unattempted"))).toBeNull();
    expect(screen.queryByTestId(puzzleDailyTestid.streak)).toBeNull();
    expect(screen.getByRole("link", { name: "Sign in to keep your marks and a streak" })).toHaveAttribute("href", "/login");
    expect(server.to("GET", "/api/puzzles/me")).toEqual([]);
  });
});
