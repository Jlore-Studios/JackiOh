// #8361: Puzzle Rush and Rush battles, with a stubbed server and a scripted host. R8361000: every clock is the server's;
// R8361001: a rematch goes to the friend the battle names, and one press after a rated battle searches again.
// R9110000: every way off a live Rush or battle asks first.

import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { RUSH_BATTLE_POLL_MS, RUSH_DURATION_MS, RUSH_GRACE_MS } from "@jackioh/server-config";

import { testid } from "../game/contract.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { announceAccountChange } from "../net/gate.ts";
import { noteGuestPlay } from "../net/guestPlay.ts";
import { navigate, paths } from "../net/navigate.ts";
import { leaveFirst } from "../net/navigate.ts";
import type { RushAnswer, RushBattle, RushRun } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { reloadPage } from "../net/update.ts";
import type { SocialRush } from "../net/social.ts";
import { navTestid } from "../routes/nav.tsx";
import { pressBack, pressForward } from "../test/history.ts";
import { settle } from "../test/settle.ts";
import { press } from "../test/ui.ts";
import { restoreWakeLock, stubWakeLock, type WakeLockStub } from "../test/wakeLock.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { ChallengeToast } from "../together/ChallengeToast.tsx";
import { stopFollowingChallenge } from "../together/follow.ts";
import { reloadSocial, useSocialReads } from "../together/socialPoll.ts";
import { rushToastTestid } from "../together/testids.ts";
import { RUSH_REREAD_MS, RUSH_SETTLE_MARGIN_MS, RUSH_TICK_MS } from "./config.ts";
import { decidedBy } from "./BattleScreen.tsx";
import { expectHeld, expectShown, heldReply, lineIn } from "./test/heldLines.ts";
import { SUBMITTED_LOG, puzzleFixture, puzzleHost, type PuzzleHost } from "./test/host.ts";
import { loadPuzzleBoard } from "./boardChunk.ts";
import { puzzlesTestid } from "./testids.ts";
import { answeredAt, newGuestRun, useGuestRush } from "./useGuestRush.ts";
import { nextReadIn } from "./useRushRun.ts";
import { goalWords } from "./words.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()) }));
// jsdom's `location.reload` cannot be replaced, so R9308000's reload is watched through this seam.
vi.mock("../net/update.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), reloadPage: vi.fn() }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

/** The server's clock, an hour ahead of this device's. */
const AHEAD_MS = 3_600_000;
const serverNow = (): number => Date.now() + AHEAD_MS;
const NO_RUSH: SocialRush = { incoming: [], outgoing: [], battle: null };

const OWN = {
  rating: 1000,
  rated: 0,
  battleRating: 1015,
  battleGames: 2,
  solved: { easy: 0, medium: 0, hard: 0 },
  dailies: { easy: 0, medium: 0, hard: 0 },
  rushBest: { easy: 7, medium: 3, hard: 1, mixed: 5 },
  streak: 0,
  hallSolved: 0,
};

function run(over: Partial<RushRun> = {}): RushRun {
  const now = serverNow();
  const k = over.k ?? 0;
  return { id: "run-1", rush: "easy", k, score: 0, strikes: 0, now, startedAt: now, deadline: now + RUSH_DURATION_MS, finishedAt: null, puzzle: puzzleFixture(`rush-${String(k)}`), ...over };
}

function moved(over: Partial<RushAnswer>): RushAnswer {
  return { ...run(over), verdict: { solved: true, reason: "judged" }, tooFast: false, ...over };
}

function battle(over: Partial<RushBattle> = {}): RushBattle {
  const now = serverNow();
  return {
    id: "b-1",
    kind: "rated",
    state: "playing",
    now,
    startsAt: now,
    deadline: now + RUSH_DURATION_MS,
    you: { name: "Me#1", score: 0, strikes: 0, finished: false, runId: "run-1" },
    opponent: { name: "Ann#2", score: 0, strikes: 0, finished: false },
    friendId: null,
    result: null,
    rating: null,
    ...over,
  };
}

function serve(own: Partial<Record<string, (call: Call) => Reply | Promise<Reply> | undefined>> = {}): StubServer {
  return stubServer((call) => {
    const mine = own[`${call.method} ${call.path}`]?.(call);
    if (mine !== undefined) return mine;
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody() };
      case "GET /api/puzzles/me":
        return { status: 200, body: OWN };
      case "POST /api/puzzles/rush":
        return { status: 200, body: run() };
      case "GET /api/puzzles/rush/run-1":
        return { status: 200, body: run() };
      case "DELETE /api/puzzles/battles/queue":
        return { status: 204 };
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

function HeldBattle(): ReactElement {
  return <p data-testid="held-battle">{useSocialReads().rush.battle}</p>;
}

/** The screen under the shell's toasts, whose poll names the battle the player is in. */
function openInShell(path: string): void {
  at(path);
  render(
    <>
      <ChallengeToast />
      <HeldBattle />
      <PuzzlesPage hostFactory={puzzleHost().factory} />
    </>,
  );
}

/** Waits for a Submit that can be pressed: between two puzzles the finished board stays, taking none. */
async function submit(): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
  });
  fireEvent.click(screen.getByTestId(testid.endTurn));
}

// R9337000: the board is a chunk of its own; in before a test waits for one, as it is behind the menu in a browser.
beforeAll(async () => {
  await loadPuzzleBoard();
});

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  signIn();
  announceAccountChange();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  stopFollowingChallenge();
  vi.unstubAllGlobals();
  at("/");
});

describe("Puzzle Rush", () => {
  it("picks a Rush by name with the player's best, and starts it", async () => {
    const server = serve();
    open("/puzzles/rush");
    for (const [rush, best] of Object.entries(OWN.rushBest)) {
      await waitFor(() => {
        expect(screen.getByTestId(puzzlesTestid.rushStart(rush as keyof typeof OWN.rushBest))).toHaveTextContent(`Your best: ${String(best)}`);
      });
    }
    fireEvent.click(screen.getByTestId(puzzlesTestid.rushStart("mixed")));
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-0");
    expect(server.to("POST", "/api/puzzles/rush")[0]?.body).toEqual({ rush: "mixed" });
    expect(window.location.pathname + window.location.search).toBe("/puzzles/rush?run=run-1");
    expect(server.to("GET", "/api/puzzles/rush/run-1"), "the start's answer is the first puzzle").toHaveLength(0);
  });

  it("R8361000 a reload goes on with the run, counting down on the server's clock", async () => {
    serve({ "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ k: 4, score: 3, strikes: 1, deadline: serverNow() + 65_000 }) }) });
    open("/puzzles/rush?run=run-1");
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-4");
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toHaveTextContent(/1:0[3-5]/u);
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 3");
    expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 1 of 3");
  });

  it("a run that will not read says so, and Try again reads it", async () => {
    let down = true;
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => (down ? refusal(500, "internal", "down") : { status: 200, body: run({ k: 2, score: 2 }) }),
    });
    open("/puzzles/rush?run=run-1");
    const retry = await screen.findByTestId(puzzlesTestid.retry);
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    down = false;
    fireEvent.click(retry);
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-2");
    expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(2);
  });

  it("R9032000 a Rush left midway and reached by Back is read again", async () => {
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ k: 2, score: 2, strikes: 1, deadline: serverNow() + 65_000 }) }),
    });
    open("/puzzles/rush");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-0");
    expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(0);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
    await pressBack();
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-2");
    });
    expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(1);
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toHaveTextContent(/1:0[3-5]/u);
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 2");
    expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 1 of 3");
  });

  it("R9032000 a finished Rush reached by Back shows its end", async () => {
    const over = { k: 1, score: 1, strikes: 3, puzzle: null, finishedAt: serverNow() };
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run(over) }),
      "POST /api/puzzles/rush/run-1/submit": () => ({ status: 200, body: moved(over) }),
    });
    open("/puzzles/rush");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Pick another Rush" }));
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
    await pressBack();
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toHaveTextContent("Solved: 1");
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(1);
  });

  it("sends each Submit with its number and loads the next puzzle, and the last strike ends the run", async () => {
    const answers = [
      moved({ k: 1, score: 1 }),
      moved({ k: 2, score: 1, strikes: 3, puzzle: null, finishedAt: serverNow(), verdict: { solved: false, reason: "judged" } }),
    ];
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ strikes: 2 }) }),
      "POST /api/puzzles/rush/run-1/submit": () => ({ status: 200, body: answers.shift() }),
    });
    const host = open("/puzzles/rush?run=run-1", puzzleHost([true, false]));
    await submit();
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    expect(await screen.findByTestId(puzzlesTestid.rushLast)).toHaveTextContent("Last one solved.");
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toHaveTextContent("Solved: 1");
    expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 3 of 3");
    expect(await screen.findByTestId(puzzlesTestid.rushBest)).toHaveTextContent("Your best: 7");
    expect(server.to("POST", "/api/puzzles/rush/run-1/submit").map((call) => call.body)).toEqual([
      { k: 0, log: SUBMITTED_LOG },
      { k: 1, log: SUBMITTED_LOG },
    ]);
    fireEvent.click(screen.getByTestId(puzzlesTestid.rushAgain));
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/rush")[0]?.body).toEqual({ rush: "easy" });
    });
  });

  it("an answer that never arrived is sent again as it was, and one the run moved past reads the run", async () => {
    const replies: Reply[] = [refusal(500, "internal", "down"), refusal(409, "conflict", "moved on")];
    let k = 0;
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ k }) }),
      "POST /api/puzzles/rush/run-1/submit": () => replies.shift(),
    });
    const host = open("/puzzles/rush?run=run-1");
    await submit();
    const resend = await screen.findByTestId(puzzlesTestid.rushResend);
    k = 1;
    fireEvent.click(resend);
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    const [first, second] = server.to("POST", "/api/puzzles/rush/run-1/submit");
    expect(second?.body).toEqual(first?.body);
  });

  it("R8361000 an answer the server took but whose reply was lost, sent again, reads the run", async () => {
    // The first puzzle is answered and its reply lands; the second is a strike whose reply is lost.
    let held = run();
    const replies: ((call: Call) => Reply)[] = [
      () => {
        held = run({ k: 1, score: 1 });
        return { status: 200, body: moved({ k: 1, score: 1 }) };
      },
      () => {
        held = run({ k: 2, score: 1, strikes: 1 });
        return refusal(502, "bad_gateway", "the reply was lost");
      },
      () => refusal(409, "conflict", "moved on"),
    ];
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: held }),
      "POST /api/puzzles/rush/run-1/submit": (call) => replies.shift()?.(call),
    });
    const host = open("/puzzles/rush?run=run-1", puzzleHost([true, false]));
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.rushLast)).toHaveTextContent("Last one solved.");
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushResend));
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1", "rush-2"]);
    });
    expect(server.to("POST", "/api/puzzles/rush/run-1/submit").map((call) => (call.body as { k: number }).k)).toEqual([0, 1, 1]);
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
    expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 1 of 3");
    expect(screen.queryByTestId(puzzlesTestid.rushResend)).toBeNull();
    // Unspecified (docs/implicit-states.md, RC7): the line still tells how the answer before went, as no reply told of this one.
    expect(screen.getByTestId(puzzlesTestid.rushLast)).toHaveTextContent("Last one solved.");
  });

  it("R8361000 a timed read that lands after a later answer never puts the answered puzzle back", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const started = run();
    let slow: ((reply: Reply) => void) | null = null;
    let reads = 0;
    const replies: Reply[] = [refusal(500, "internal", "down"), { status: 200, body: moved({ k: 1, score: 1 }) }];
    serve({
      "GET /api/puzzles/rush/run-1": () => {
        reads += 1;
        if (reads === 1) return { status: 200, body: started };
        return new Promise<Reply>((resolve) => {
          slow = resolve;
        });
      },
      "POST /api/puzzles/rush/run-1/submit": () => replies.shift(),
    });
    const host = open("/puzzles/rush?run=run-1");
    await submit();
    // The monotonic clock is advanced past the deadline, so the run looks due a read while a puzzle is up.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2 * RUSH_DURATION_MS);
    });
    const resend = await screen.findByTestId(puzzlesTestid.rushResend);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(RUSH_REREAD_MS + 100);
    });
    expect(slow, "the timed read is out").not.toBeNull();
    fireEvent.click(resend);
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    await act(async () => {
      slow?.({ status: 200, body: started });
      await Promise.resolve();
    });
    await settle();
    expect(host.started()).toEqual(["rush-0", "rush-1"]);
    expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-1");
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
  });

  it("a 409 whose reread fails is read again by the resend", async () => {
    let reads = 0;
    const server = serve({
      "GET /api/puzzles/rush/run-1": () => {
        reads += 1;
        if (reads === 1) return { status: 200, body: run() };
        return reads === 2 ? refusal(500, "internal", "down") : { status: 200, body: run({ k: 1, score: 1 }) };
      },
      "POST /api/puzzles/rush/run-1/submit": () => refusal(409, "conflict", "moved on"),
    });
    const host = open("/puzzles/rush?run=run-1");
    await submit();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushResend));
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    expect(server.to("POST", "/api/puzzles/rush/run-1/submit"), "the answer the run moved past is not sent again").toHaveLength(1);
    expect(reads).toBe(3);
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
    expect(screen.queryByTestId(puzzlesTestid.rushResend)).toBeNull();
  });

  it("R8361000 when a run is worth reading again, by the server's clock", () => {
    const at0 = run({ now: 0, startedAt: 1_000, deadline: 10_000 });
    const settled = 10_000 + RUSH_GRACE_MS + RUSH_SETTLE_MARGIN_MS;
    expect(nextReadIn(at0, 400), "a battle's start").toBe(600);
    expect(nextReadIn(at0, 2_000), "its end").toBe(settled - 2_000);
    expect(nextReadIn({ ...at0, puzzle: null }, 2_000), "a puzzle not dealt yet").toBe(RUSH_REREAD_MS);
    expect(nextReadIn(at0, settled + 1), "an end not settled yet").toBe(RUSH_REREAD_MS);
    expect(nextReadIn({ ...at0, finishedAt: 9_000 }, settled)).toBeNull();
  });

  describe("a guest's Rush (R10637004)", () => {
    const NEXT = "GET /api/puzzles/next";

    /** Guest play on or off, and a puzzle `g-<k>` for a run that has had `k`, unless `next` answers. */
    function serveGuest(on = true, next: (k: number) => Reply | undefined = () => undefined): StubServer {
      window.localStorage.clear();
      announceAccountChange();
      noteGuestPlay(null);
      return serve({
        "GET /api/device-accounts": () => (on ? { status: 200, body: { open: false, siteKey: null } } : refusal(404, "not_found", "no such endpoint")),
        [NEXT]: ({ query }) => {
          const k = (query.get("dealt") ?? "").split(",").filter((id) => id !== "").length;
          return next(k) ?? { status: 200, body: { puzzle: puzzleFixture(`g-${String(k)}`), rating: null } };
        },
      });
    }

    async function board(id: string): Promise<void> {
      await waitFor(() => {
        expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", id);
      });
    }

    afterEach(() => {
      noteGuestPlay(null);
    });

    it("R10637004 runs in the page, sends the server no answer, and says at its end that an account keeps the score", async () => {
      const server = serveGuest();
      open("/puzzles/rush", puzzleHost([true, false, false, false]));
      fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("mixed")));
      await board("g-0");
      await submit();
      await board("g-1");
      expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
      for (const k of [2, 3]) {
        await submit();
        await board(`g-${String(k)}`);
      }
      expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 2 of 3");
      await submit();
      const end = await screen.findByTestId(puzzlesTestid.rushEnd);
      expect(end).toHaveTextContent("Solved: 1");
      expect(end).toHaveTextContent("Answered: 4");
      expect(end).not.toHaveTextContent("Your best");
      expect(screen.getByTestId(puzzlesTestid.rushUnkept)).toHaveTextContent("Your score isn't kept. An account keeps it. Sign in");
      const asked = server.calls.filter((call) => call.path.startsWith("/api/puzzles/"));
      expect(asked.map((call) => [call.method, call.path, call.query.get("rush"), call.query.get("dealt")])).toEqual(
        ["", "g-0", "g-0,g-1", "g-0,g-1,g-2"].map((dealt) => ["GET", "/api/puzzles/next", "mixed", dealt]),
      );
      expect(asked.every((call) => call.headers.authorization === undefined)).toBe(true);
      fireEvent.click(screen.getByTestId(puzzlesTestid.rushAgain));
      await board("g-0");
      expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 0");
    });

    it("R10637004 a next puzzle that does not come counts nothing twice, and Try again asks for it", async () => {
      let down = true;
      serveGuest(true, (k) => (k === 1 && down ? refusal(503, "unavailable", "later") : undefined));
      open("/puzzles/rush");
      fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
      await board("g-0");
      await submit();
      const again = await screen.findByTestId(puzzlesTestid.rushResend);
      expect(again.parentElement).toHaveTextContent("The next puzzle didn't load.");
      down = false;
      fireEvent.click(again);
      await board("g-1");
      expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
    });

    it("R10637004 the clock ends it, with its grace for an answer on its way", () => {
      const started = newGuestRun("easy", puzzleFixture("g-0"));
      const { deadline } = started;
      expect(deadline - started.startedAt).toBe(RUSH_DURATION_MS);
      expect(answeredAt(started, true, deadline)).toMatchObject({ k: 1, score: 1, strikes: 0, finishedAt: null });
      expect(answeredAt(started, true, deadline + RUSH_GRACE_MS)).toMatchObject({ k: 1, score: 1, puzzle: null, finishedAt: deadline + RUSH_GRACE_MS });
      expect(answeredAt(started, true, deadline + RUSH_GRACE_MS + 1)).toMatchObject({ k: 0, score: 0, puzzle: null });
      const last = { ...started, k: 5, score: 3, strikes: 2 };
      expect(answeredAt(last, false, deadline)).toMatchObject({ k: 6, score: 3, strikes: 3, puzzle: null, finishedAt: deadline });
      const over = { ...started, finishedAt: 1 };
      expect(answeredAt(over, true, 2)).toBe(over);

      vi.useFakeTimers();
      const first = newGuestRun("easy", puzzleFixture("g-0"));
      const { result } = renderHook(() => useGuestRush(first));
      act(() => {
        vi.advanceTimersByTime(RUSH_DURATION_MS + RUSH_GRACE_MS - 1);
      });
      expect(result.current.run?.finishedAt).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(result.current.run).toMatchObject({ puzzle: null, score: 0 });
      expect(result.current.run?.finishedAt).not.toBeNull();
    });

    it("R10637004 a next puzzle that comes after the deadline is not dealt: the run ends, its answer counted", async () => {
      let come: (reply: Reply) => void = () => undefined;
      const server = serve({ [NEXT]: () => new Promise<Reply>((resolve) => (come = resolve)) });
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const { result } = renderHook(() => useGuestRush(newGuestRun("easy", puzzleFixture("g-0"))));
      const played = { log: [], clientMs: 1, heroFell: false, verdict: { solved: true } } as unknown as Parameters<typeof result.current.send>[0];
      await act(async () => {
        // Well before the deadline, so real time passing under `shouldAdvanceTime` cannot push the answer past it.
        await vi.advanceTimersByTimeAsync(RUSH_DURATION_MS - 10_000);
      });
      act(() => {
        result.current.send(played);
        // Pressed again while the next one is on its way.
        result.current.send(played);
      });
      expect(result.current).toMatchObject({ sending: "sending", last: "solved", run: { k: 1, score: 1, finishedAt: null } });
      await waitFor(() => {
        expect(server.to("GET", "/api/puzzles/next")).toHaveLength(1);
      });
      await act(async () => {
        // Past the deadline, so the late puzzle is not dealt: the run ends with its answer counted.
        await vi.advanceTimersByTimeAsync(10_002);
        come({ status: 200, body: { puzzle: puzzleFixture("g-1"), rating: null } });
      });
      await waitFor(() => {
        expect(result.current.sending).toBe("no");
      });
      expect(result.current.run).toMatchObject({ k: 1, score: 1, puzzle: null });
      expect(result.current.run?.finishedAt).not.toBeNull();
    });

    it("R10637004 the clock ends a run whose next puzzle never came, its answer counted", async () => {
      serve({ [NEXT]: () => refusal(503, "unavailable", "later") });
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const { result } = renderHook(() => useGuestRush(newGuestRun("easy", puzzleFixture("g-0"))));
      const played = { log: [], clientMs: 1, heroFell: false, verdict: { solved: true } } as unknown as Parameters<typeof result.current.send>[0];
      act(() => {
        result.current.send(played);
      });
      await waitFor(() => {
        expect(result.current.sending).toBe("undealt");
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(RUSH_DURATION_MS + RUSH_GRACE_MS);
      });
      expect(result.current.run).toMatchObject({ k: 1, score: 1, puzzle: null });
      expect(result.current.run?.finishedAt).not.toBeNull();
    });

    it("R10637004 leaving a live one asks first, and says the score is not kept", async () => {
      serveGuest();
      open("/puzzles/rush");
      fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
      await board("g-0");
      fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
      expect(screen.getByTestId(puzzlesTestid.leaveDialog)).toHaveTextContent("Your score isn't kept, so this Rush ends here.");
      fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
      await waitFor(() => {
        expect(window.location.pathname).toBe(paths.puzzles);
      });
    });

    it("R10637004 a Rush battle needs an account whether guest play is on or off, and a Rush does while it is off", async () => {
      for (const on of [true, false]) {
        serveGuest(on);
        open("/puzzles/battle");
        expect(await screen.findByTestId(puzzlesTestid.signIn)).toBeInTheDocument();
        cleanup();
      }
      const server = serveGuest(false);
      open("/puzzles/rush");
      await waitFor(() => {
        expect(server.to("GET", "/api/device-accounts")).toHaveLength(1);
      });
      await settle();
      expect(screen.getByTestId(puzzlesTestid.signIn)).toBeInTheDocument();
      expect(screen.queryByTestId(puzzlesTestid.rushPicker)).toBeNull();
    });
  });

  it("asks a guest to sign in", async () => {
    window.localStorage.clear();
    announceAccountChange();
    serve();
    open("/puzzles/rush");
    expect(await screen.findByTestId(puzzlesTestid.signIn)).toHaveAttribute("href", "/login");
    expect(screen.queryByTestId(puzzlesTestid.rushPicker)).toBeNull();
  });
});

describe("R9218000 the player's numbers arriving after the screen", () => {
  it("R9218000 the Rush list, a Rush's end and the battle lobby hold the player's numbers", async () => {
    const over = run({ k: 1, score: 1, strikes: 3, puzzle: null, finishedAt: serverNow() });
    const screens = [
      {
        path: "/puzzles/rush",
        root: puzzlesTestid.rushPicker,
        line: () => lineIn(screen.getByTestId(puzzlesTestid.rushStart("easy")), ".plaque__line"),
        value: null,
        words: "Your best: 7",
      },
      {
        path: "/puzzles/rush?run=run-1",
        root: puzzlesTestid.rushEnd,
        line: () => lineIn(screen.getByTestId(puzzlesTestid.rushEnd), ":scope > p:not([class~='puzzles-own'])"),
        value: puzzlesTestid.rushBest,
        words: "Your best: 7",
      },
      {
        path: "/puzzles/battle",
        root: puzzlesTestid.battleLobby,
        line: () => lineIn(screen.getByTestId(puzzlesTestid.battleLobby), "p:nth-of-type(2)"),
        value: puzzlesTestid.battleRating,
        words: "Your battle rating: 1,015",
      },
    ];
    for (const { path, root, line, value, words } of screens) {
      const own = heldReply();
      serve({ "GET /api/puzzles/me": () => own.reply, "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: over }) });
      open(path);
      await screen.findByTestId(root);
      const held = line();
      const beside = held.parentElement?.children.length;
      expectHeld(held);
      if (value !== null) expect(screen.queryByTestId(value)).toBeNull();
      own.release({ status: 200, body: OWN });
      await waitFor(() => {
        expectShown(held);
      });
      expect(held).toHaveTextContent(words);
      expect(line(), "filled where it stood").toBe(held);
      expect(held.parentElement?.children).toHaveLength(beside ?? 0);
      if (value !== null) expect(screen.getByTestId(value)).toBe(held);
      cleanup();

      const server = serve({ "GET /api/puzzles/me": () => refusal(500, "internal", "down"), "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: over }) });
      open(path);
      await screen.findByTestId(root);
      await waitFor(() => {
        expect(server.to("GET", "/api/puzzles/me")).toHaveLength(1);
      });
      await settle();
      expectHeld(line());
      if (value !== null) expect(screen.queryByTestId(value)).toBeNull();
      expect(screen.queryByRole("alert")).toBeNull();
      cleanup();
    }
  });
});

const QUEUE = "/api/puzzles/battles/queue";
const waiting = (): Reply => ({ status: 200, body: { state: "waiting", battleId: null } });
const ratedOver = (): Reply => ({ status: 200, body: battle({ state: "over", result: "win", rating: { before: 1000, after: 1015 } }) });

describe("Rush battles", () => {
  it("waits in the queue, asking again, until it is matched", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let asks = 0;
    const server = serve({
      "POST /api/puzzles/battles/queue": () => {
        asks += 1;
        return { status: 200, body: asks < 3 ? { state: "waiting", battleId: null } : { state: "matched", battleId: "b-1" } };
      },
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ startsAt: serverNow() + 4_000 }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ startedAt: serverNow() + 4_000, puzzle: null }) }),
    });
    open("/puzzles/battle");
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.battleRating)).toHaveTextContent("1,015");
    });
    fireEvent.click(screen.getByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    await vi.advanceTimersByTimeAsync(2 * RUSH_BATTLE_POLL_MS + 100);
    expect(await screen.findByTestId(puzzlesTestid.battleCountdown)).toHaveTextContent("Ann#2");
    expect(asks).toBe(3);
    expect(window.location.search).toBe("?id=b-1");
    expect(server.to("DELETE", "/api/puzzles/battles/queue"), "a matched player leaves nothing").toHaveLength(0);
  });

  it("a wall-clock step does not move the seconds before a battle", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    // Held by hand, so only the wall clock moves when the test steps it.
    let mono = 1_000_000;
    const held = vi.spyOn(performance, "now").mockImplementation(() => mono);
    try {
      const startsAt = serverNow() + 20_000;
      const first = battle({ startsAt });
      const before = run({ startedAt: startsAt, puzzle: null });
      let reads = 0;
      serve({
        // Only the first read answers: a later one would anchor the start again and hide a jump.
        "GET /api/puzzles/battles/b-1": () => {
          reads += 1;
          return reads === 1 ? { status: 200, body: first } : new Promise<Reply>(() => undefined);
        },
        "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: before }),
      });
      open("/puzzles/battle?id=b-1");
      const countdown = await screen.findByTestId(puzzlesTestid.battleCountdown);
      const repaint = (): Promise<void> =>
        act(async () => {
          await vi.advanceTimersByTimeAsync(RUSH_TICK_MS);
        });
      expect(countdown).toHaveTextContent("Starts in 20");
      const wall = Date.now();
      for (const step of [8_000, -60_000]) {
        vi.setSystemTime(wall + step);
        await repaint();
        expect(countdown, String(step)).toHaveTextContent("Starts in 20");
      }
      mono += 5_000;
      await repaint();
      expect(countdown).toHaveTextContent("Starts in 15");
    } finally {
      held.mockRestore();
    }
  });

  it("leaves the queue when asked", async () => {
    const server = serve({ "POST /api/puzzles/battles/queue": () => ({ status: 200, body: { state: "waiting", battleId: null } }) });
    open("/puzzles/battle");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleQueueLeave));
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    expect(server.to("DELETE", "/api/puzzles/battles/queue").length).toBeGreaterThan(0);
  });

  it("R9487000 a refused Leave keeps the queue up, and the next answer opens the battle", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let paired = false;
    const server = serve({
      [`POST ${QUEUE}`]: () => (paired ? { status: 200, body: { state: "matched", battleId: "b-1" } } : waiting()),
      [`DELETE ${QUEUE}`]: () => {
        paired = true;
        return refusal(409, "conflict", "your Rush battle is starting");
      },
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ startsAt: serverNow() + 4_000 }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ startedAt: serverNow() + 4_000, puzzle: null }) }),
    });
    open("/puzzles/battle");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleQueueLeave));
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.battleQueueLeave)).toBeEnabled();
    });
    expect(server.to("DELETE", QUEUE)).toHaveLength(1);
    expect(screen.getByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.battleLobby)).toBeNull();
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    expect(await screen.findByTestId(puzzlesTestid.battleCountdown)).toHaveTextContent("Ann#2");
    expect(address()).toBe("/puzzles/battle?id=b-1");
  });

  it("both scores follow the polls, and the end says who won and moves the battle rating", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let now = battle();
    serve({ "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: now }), [`POST ${QUEUE}`]: waiting });
    open("/puzzles/battle?id=b-1");
    expect(await screen.findByTestId(puzzlesTestid.battleRival)).toHaveTextContent("Ann#2: 0 solved");
    now = battle({ opponent: { name: "Ann#2", score: 4, strikes: 1, finished: false } });
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    await waitFor(() => {
      expect(screen.getByTestId(puzzlesTestid.battleRival)).toHaveTextContent("Ann#2: 4 solved · Strikes: 1 of 3");
    });
    now = battle({
      you: { name: "Me#1", score: 4, strikes: 3, finished: true, runId: "run-1" },
      opponent: { name: "Ann#2", score: 4, strikes: 1, finished: false },
    });
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    expect(await screen.findByTestId(puzzlesTestid.battleWait)).toHaveTextContent("Ann#2 is still playing.");
    now = battle({
      state: "over",
      result: "loss",
      rating: { before: 1015, after: 1003 },
      you: { name: "Me#1", score: 4, strikes: 3, finished: true, runId: "run-1" },
      opponent: { name: "Ann#2", score: 4, strikes: 1, finished: true },
    });
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    const result = await screen.findByTestId(puzzlesTestid.battleResult);
    expect(result).toHaveAttribute("data-result", "loss");
    expect(screen.getByTestId(puzzlesTestid.battleReason)).toHaveTextContent("the fewer strikes win");
    expect(screen.getByTestId(puzzlesTestid.battleRating)).toHaveTextContent("1,015 to 1,003 (-12)");
    expect(screen.queryByTestId(puzzlesTestid.battleRematch)).toBeNull();
    fireEvent.click(screen.getByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
  });

  it("R8361001 one press of Find another opponent searches, and leaving the queue shows the battle page", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const server = serve({ "GET /api/puzzles/battles/b-1": ratedOver, [`POST ${QUEUE}`]: waiting });
    open("/puzzles/battle?id=b-1");
    const find = await screen.findByTestId(puzzlesTestid.battleFind);
    expect(server.to("POST", QUEUE)).toHaveLength(0);
    fireEvent.click(find);
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    expect(address()).toBe("/puzzles/battle");
    expect(server.to("POST", QUEUE).length).toBeGreaterThan(0);
    fireEvent.click(screen.getByTestId(puzzlesTestid.battleQueueLeave));
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    expect(server.to("DELETE", QUEUE).length).toBeGreaterThan(0);
    const asked = server.to("POST", QUEUE).length;
    await vi.advanceTimersByTimeAsync(2 * RUSH_BATTLE_POLL_MS + 50);
    expect(server.to("POST", QUEUE)).toHaveLength(asked);
  });

  it("R8361001 Back and Forward after Find another opponent never join the queue again", async () => {
    const server = serve({ "GET /api/puzzles/battles/b-1": ratedOver, [`POST ${QUEUE}`]: waiting });
    open("/puzzles/battle?id=b-1");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    await pressBack();
    expect(await screen.findByTestId(puzzlesTestid.battleResult)).toBeInTheDocument();
    expect(server.to("DELETE", QUEUE)).toHaveLength(1);
    const asked = server.to("POST", QUEUE).length;
    await pressForward();
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    expect(server.to("POST", QUEUE)).toHaveLength(asked);
    // The next press searches as the first did.
    await pressBack();
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    expect(server.to("POST", QUEUE).length).toBeGreaterThan(asked);
  });

  it("R8361001 the battle page opened by its address or from the Rush picker waits for the button", async () => {
    const server = serve({ [`POST ${QUEUE}`]: waiting });
    open("/puzzles/battle");
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    cleanup();
    open("/puzzles/rush");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleOpen));
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    expect(server.to("POST", QUEUE)).toHaveLength(0);
  });

  it("names what decided each result", () => {
    const side = (score: number, strikes: number): RushBattle["opponent"] => ({ name: "Ann#2", score, strikes, finished: true });
    const you = (score: number, strikes: number): RushBattle["you"] => ({ ...side(score, strikes), runId: "run-1" });
    const over = (mine: [number, number], theirs: [number, number], result: RushBattle["result"]): string =>
      decidedBy(battle({ state: "over", you: you(...mine), opponent: side(...theirs), result }));
    expect(over([5, 3], [4, 0], "win")).toBe("The most solved wins.");
    expect(over([4, 1], [4, 2], "win")).toMatch(/fewer strikes/u);
    expect(over([4, 1], [4, 1], "loss")).toMatch(/earlier last solve/u);
    expect(over([4, 1], [4, 1], "draw")).toMatch(/same solves, strikes and time/u);
  });

  it("R8361001 a friend battle offers a rematch to the friend it names, and takes the challenger to it", async () => {
    let rush: SocialRush = NO_RUSH;
    const me = { profileId: "profile-1", username: "Me#1" };
    const ann = { profileId: "f-ann", username: "Ann#2" };
    const server = serve({
      "GET /api/social": () => ({ status: 200, body: { incoming: [], outgoing: [], unread: {}, rush } }),
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ kind: "friend", state: "over", result: "win", friendId: "f-ann" }) }),
      "POST /api/puzzles/battles/challenges": () => {
        rush = { ...NO_RUSH, outgoing: [{ challengeId: "c-1", from: me, to: ann, expiresAt: "2099-01-01T00:00:00.000Z" }] };
        return { status: 201, body: { challengeId: "c-1", expiresAt: "2099-01-01T00:00:00.000Z" } };
      },
      "GET /api/puzzles/battles/b-2": () => ({ status: 200, body: battle({ id: "b-2", kind: "friend", friendId: "f-ann", startsAt: serverNow() + 4_000 }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ startedAt: serverNow() + 4_000, puzzle: null }) }),
    });
    openInShell("/puzzles/battle?id=b-1");
    const rematch = await screen.findByTestId(puzzlesTestid.battleRematch);
    expect(screen.queryByTestId(puzzlesTestid.battleFind)).toBeNull();
    fireEvent.click(rematch);
    expect(await screen.findByText(/Challenge sent\. The battle starts when Ann#2 accepts\./u)).toBeInTheDocument();
    expect(server.to("POST", "/api/puzzles/battles/challenges")[0]?.body).toEqual({ friendId: "f-ann" });
    // Ann accepts; this read stands for the poll's next one.
    rush = { ...NO_RUSH, battle: "b-2" };
    reloadSocial();
    expect(await screen.findByTestId(puzzlesTestid.battleCountdown)).toHaveTextContent("Ann#2");
    expect(window.location.pathname + window.location.search).toBe("/puzzles/battle?id=b-2");
    expect(screen.queryByTestId(rushToastTestid.battle)).toBeNull();
  });

  it.each([
    { how: "the battle is over", ended: { state: "over", result: "win" } as const, shows: puzzlesTestid.battleResult },
    { how: "their own run is done", ended: { you: { name: "Me#1", score: 1, strikes: 3, finished: true, runId: "run-1" } }, shows: puzzlesTestid.battleWait },
  ])("R8361002 a player matched again after $how sees no notice of the earlier battle", async ({ ended, shows }) => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let first = battle();
    // The server names no battle once the player's part in one is done, and pushes nothing to say so.
    let rush: SocialRush = { ...NO_RUSH, battle: "b-1" };
    let asks = 0;
    serve({
      "GET /api/social": () => ({ status: 200, body: { incoming: [], outgoing: [], unread: {}, rush } }),
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: first }),
      "POST /api/puzzles/battles/queue": () => {
        asks += 1;
        return { status: 200, body: asks < 2 ? { state: "waiting", battleId: null } : { state: "matched", battleId: "b-2" } };
      },
      "GET /api/puzzles/battles/b-2": () => ({
        status: 200,
        body: battle({ id: "b-2", startsAt: serverNow() + 60_000, you: { name: "Me#1", score: 0, strikes: 0, finished: false, runId: "run-2" } }),
      }),
      "GET /api/puzzles/rush/run-2": () => ({ status: 200, body: run({ id: "run-2", startedAt: serverNow() + 60_000, puzzle: null }) }),
    });
    openInShell("/puzzles/battle?id=b-1");
    await waitFor(() => {
      expect(screen.getByTestId("held-battle")).toHaveTextContent("b-1");
    });
    first = battle(ended);
    rush = NO_RUSH;
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    expect(await screen.findByTestId(shows)).toBeInTheDocument();
    act(() => {
      navigate(paths.puzzlesBattle);
    });
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    expect(screen.queryByTestId(rushToastTestid.battle)).toBeNull();
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    await waitFor(() => {
      expect(window.location.search).toBe("?id=b-2");
    });
    expect(await screen.findByText(/You against Ann#2\./u)).toBeInTheDocument();
    expect(screen.queryByTestId(rushToastTestid.battle)).toBeNull();
  });
});

const address = (): string => window.location.pathname + window.location.search;

const question = (): HTMLElement | null => screen.queryByTestId(puzzlesTestid.leaveDialog);

/** Every way of saying Stay: its button, Escape and a click outside. */
const stays: ReadonlyArray<() => void> = [
  () => fireEvent.click(screen.getByTestId(puzzlesTestid.leaveStay)),
  () => press("Escape"),
  () => {
    const scrim = document.querySelector(".dialog-scrim");
    if (scrim === null) throw new Error("no scrim");
    fireEvent.click(scrim);
  },
];

describe("leaving a Rush or a battle that is still running", () => {
  it("R9110000 a running Rush asks before Leave and before the browser's Back", async () => {
    serve();
    open("/puzzles/rush");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(question()).toHaveTextContent("Leave this Rush?");
    expect(question()).toHaveTextContent("The clock keeps running. What you solved so far still counts.");
    expect(screen.getByTestId(puzzlesTestid.leaveStay)).toHaveFocus();
    expect(address()).toBe("/puzzles/rush?run=run-1");
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
    expect(question()).toBeNull();
    expect(address()).toBe("/puzzles/rush");

    // Back to the run, then off it by the browser's Back.
    await pressBack();
    await screen.findByTestId(puzzlesTestid.board);
    await pressBack();
    expect(question()).toHaveTextContent("Leave this Rush?");
    expect(screen.getByTestId(puzzlesTestid.leaveStay)).toHaveFocus();
    expect(address()).toBe("/puzzles/rush?run=run-1");
    expect(screen.getByTestId(puzzlesTestid.board)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
    expect(address()).toBe("/puzzles/rush");
  });

  it("R9110000 Stay, Escape and a click outside keep the Rush as it was", async () => {
    const server = serve();
    at("/puzzles");
    window.history.pushState(null, "", "/puzzles/rush?run=run-1");
    const host = open("/puzzles/rush?run=run-1");
    const board = await screen.findByTestId(puzzlesTestid.board);
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0"]);
    });
    for (const stay of stays) {
      fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
      expect(question()).not.toBeNull();
      stay();
      expect(question()).toBeNull();
      expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    }
    expect(address()).toBe("/puzzles/rush?run=run-1");
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toHaveTextContent(/[45]:\d\d/u);
    expect(host.started()).toEqual(["rush-0"]);
    expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(1);
    // Back on the open question is Stay too (R2127000), and the next Back asks again.
    await pressBack();
    expect(question()).not.toBeNull();
    await pressBack();
    expect(question()).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    await pressBack();
    expect(question()).not.toBeNull();
    expect(address()).toBe("/puzzles/rush?run=run-1");
  });

  it("R9110000 a Rush battle asks before its countdown is left", async () => {
    const startsAt = serverNow() + 60_000;
    serve({
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ startsAt }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ startedAt: startsAt, puzzle: serverNow() < startsAt ? null : puzzleFixture("rush-0") }) }),
    });
    at("/puzzles");
    window.history.pushState(null, "", "/puzzles/battle?id=b-1");
    open("/puzzles/battle?id=b-1");
    await screen.findByTestId(puzzlesTestid.battleCountdown);
    await pressBack();
    expect(question()).toHaveTextContent("Leave this battle?");
    expect(question()).toHaveTextContent("It goes on without you. What you solved so far still counts.");
    expect(screen.getByTestId(puzzlesTestid.leaveStay)).toHaveFocus();
    expect(address()).toBe("/puzzles/battle?id=b-1");
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveStay));
    expect(screen.getByTestId(puzzlesTestid.battleCountdown)).toBeInTheDocument();
  });

  it("R9110000 a Rush battle's board asks before Leave and before the browser's Back", async () => {
    serve({ "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle() }) });
    at("/puzzles");
    window.history.pushState(null, "", "/puzzles/battle?id=b-1");
    open("/puzzles/battle?id=b-1");
    const board = await screen.findByTestId(puzzlesTestid.board);
    for (const stay of stays) {
      fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
      expect(question()).toHaveTextContent("Leave this battle?");
      stay();
      expect(question()).toBeNull();
      expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    }
    await pressBack();
    expect(question()).not.toBeNull();
    expect(address()).toBe("/puzzles/battle?id=b-1");
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    await waitFor(() => {
      expect(address()).toBe("/puzzles");
    });
  });

  it("R9110000 a question opened in a battle's countdown stays when the board is dealt", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const startsAt = serverNow() + 4_000;
    serve({
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ startsAt }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ startedAt: startsAt, puzzle: serverNow() < startsAt ? null : puzzleFixture("rush-0") }) }),
    });
    open("/puzzles/battle?id=b-1");
    await screen.findByTestId(puzzlesTestid.battleCountdown);
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(question()).not.toBeNull();
    await vi.advanceTimersByTimeAsync(4_100);
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
    expect(question()).toHaveTextContent("Leave this battle?");
    expect(address()).toBe("/puzzles/battle?id=b-1");
  });

  it("R9110000 a Rush's question closes by itself when the last strike ends it, and its end asks nothing", async () => {
    const over = { k: 1, score: 1, strikes: 3, puzzle: null, finishedAt: serverNow() };
    let answer: (reply: Reply) => void = () => undefined;
    const server = serve({
      "POST /api/puzzles/rush/run-1/submit": () =>
        new Promise<Reply>((resolve) => {
          answer = resolve;
        }),
      "POST /api/puzzles/rush": () => ({ status: 200, body: run({ id: "run-2" }) }),
    });
    at("/puzzles");
    window.history.pushState(null, "", "/puzzles/rush?run=run-1");
    open("/puzzles/rush?run=run-1");
    await submit();
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/rush/run-1/submit")).toHaveLength(1);
    });
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    expect(question()).not.toBeNull();
    await act(async () => {
      answer({ status: 200, body: moved(over) });
    });
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toBeInTheDocument();
    expect(question()).toBeNull();
    fireEvent.click(screen.getByTestId(puzzlesTestid.rushAgain));
    await waitFor(() => {
      expect(address()).toBe("/puzzles/rush?run=run-2");
    });
    expect(question()).toBeNull();
    expect(server.to("POST", "/api/puzzles/rush")).toHaveLength(1);
  });

  it("R9110000 a Rush whose time is up asks nothing", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const deadline = serverNow() + 2_000;
    let finishedAt: number | null = null;
    serve({ "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ deadline, finishedAt, puzzle: finishedAt === null ? puzzleFixture("rush-0") : null }) }) });
    open("/puzzles/rush?run=run-1");
    await screen.findByTestId(puzzlesTestid.board);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    finishedAt = deadline;
    await vi.advanceTimersByTimeAsync(2_000 + RUSH_GRACE_MS + RUSH_SETTLE_MARGIN_MS + 100);
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toBeInTheDocument();
    expect(question()).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Pick another Rush" }));
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
    expect(question()).toBeNull();
  });

  it("R9110000 a battle's question closes by itself when the battle is over, and its result asks nothing", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let now = battle();
    serve({ "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: now }) });
    open("/puzzles/battle?id=b-1");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.leave));
    expect(question()).not.toBeNull();
    now = battle({ state: "over", result: "win" });
    await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    expect(await screen.findByTestId(puzzlesTestid.battleResult)).toBeInTheDocument();
    expect(question()).toBeNull();
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(question()).toBeNull();
    expect(address()).toBe("/puzzles");
  });

  // Either read may be the first to know: the battle's poll, or the run's own.
  it.each<[string, boolean, number | null]>([
    ["the battle's", true, null],
    ["the run's", false, 1],
  ])("R9110000 a battle asks nothing once %s read says your run is over, while the rival plays on", async (_read, finished, finishedAt) => {
    serve({
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ you: { name: "Me#1", score: 2, strikes: 3, finished, runId: "run-1" } }) }),
      "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: run({ finishedAt, puzzle: finishedAt === null ? puzzleFixture("rush-0") : null }) }),
    });
    open("/puzzles/battle?id=b-1");
    await screen.findByTestId(puzzlesTestid.battleWait);
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(question()).toBeNull();
    expect(address()).toBe("/puzzles");
  });

  it("R9110000 a move that stays on the page closes the question", async () => {
    serve();
    open("/puzzles/rush?run=run-1");
    const board = await screen.findByTestId(puzzlesTestid.board);
    // What accepting a friend's challenge does: a request, which may fail and leave the player here.
    const move = vi.fn();
    act(() => {
      leaveFirst(move);
    });
    expect(move).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    expect(move).toHaveBeenCalledTimes(1);
    expect(question()).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
  });
});

/** The answer to the first puzzle: a strike's worth of score, and a second puzzle with another goal. */
const dealtNext = (): RushAnswer => moved({ k: 1, score: 1, strikes: 1, puzzle: puzzleFixture("rush-1", { goal: { kind: "win" } }) });

const answersNext = (): Reply => ({ status: 200, body: dealtNext() });

/** The Submits the host was sent; the board sends other actions of its own as it mounts. */
const submits = (host: PuzzleHost): number => host.acts().filter((action) => action.type === "endTurn").length;

/** Submits the first puzzle and stops before the second one starts; returns what lets it. */
async function betweenPuzzles(host: PuzzleHost): Promise<() => void> {
  await screen.findByTestId(puzzlesTestid.board);
  await waitFor(() => {
    expect(host.started()).toEqual(["rush-0"]);
  });
  const release = host.hold("start");
  await submit();
  await waitFor(() => {
    expect(host.started()).toEqual(["rush-0", "rush-1"]);
  });
  return release;
}

describe("between two puzzles", () => {
  it("the board stays between two puzzles of a Rush, with the score, the strikes and the clock live", async () => {
    serve({ "POST /api/puzzles/rush/run-1/submit": answersNext });
    const host = open("/puzzles/rush?run=run-1");
    const board = await screen.findByTestId(puzzlesTestid.board);
    const release = await betweenPuzzles(host);
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(board).toHaveAttribute("data-puzzle", "rush-0");
    expect(screen.getByTestId(puzzlesTestid.goal)).toHaveTextContent(goalWords({ kind: "lethal" }).title);
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("Solved: 1");
    expect(screen.getByTestId(puzzlesTestid.rushStrikes)).toHaveTextContent("Strikes: 1 of 3");
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.loading)).toBeNull();
    release();
    await waitFor(() => {
      expect(board).toHaveAttribute("data-puzzle", "rush-1");
    });
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(screen.getByTestId(puzzlesTestid.goal)).toHaveTextContent(goalWords({ kind: "win" }).title);
    await submit();
    await waitFor(() => {
      expect(submits(host)).toBe(2);
    });
  });

  it("the held board sends nothing, and Leave still asks", async () => {
    serve({ "POST /api/puzzles/rush/run-1/submit": answersNext });
    const host = open("/puzzles/rush?run=run-1");
    await betweenPuzzles(host);
    const sent = (): number[] => (["act", "undo", "reset"] as const).map((type) => host.count(type));
    const before = sent();
    for (const control of [testid.endTurn, puzzlesTestid.undo, puzzlesTestid.reset]) {
      expect(screen.getByTestId(control)).toBeDisabled();
      fireEvent.click(screen.getByTestId(control));
    }
    expect(sent()).toEqual(before);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    expect(question()).toHaveTextContent("Leave this Rush?");
  });

  it("an unfinished puzzle the run moved past sends no concede while it is held", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const deadline = serverNow() + 2_000;
    let now = run({ deadline });
    serve({ "GET /api/puzzles/rush/run-1": () => ({ status: 200, body: now }) });
    const host = open("/puzzles/rush?run=run-1");
    await screen.findByTestId(puzzlesTestid.board);
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0"]);
    });
    fireEvent.click(screen.getByTestId(testid.concede));
    expect(screen.getByTestId(testid.concedeConfirm)).toBeInTheDocument();
    const before = host.count("act");
    host.hold("start");
    now = run({ k: 1, deadline: deadline + RUSH_DURATION_MS });
    await vi.advanceTimersByTimeAsync(2_000 + RUSH_GRACE_MS + RUSH_SETTLE_MARGIN_MS + 100);
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0", "rush-1"]);
    });
    expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "rush-0");
    fireEvent.click(screen.getByTestId(testid.concedeConfirm));
    expect(screen.queryByTestId(testid.concedeConfirm)).toBeNull();
    expect(host.count("act")).toBe(before);
  });

  it("the board stays between two puzzles of a Rush battle", async () => {
    serve({
      "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: battle({ opponent: { name: "Ann#2", score: 4, strikes: 1, finished: false } }) }),
      "POST /api/puzzles/rush/run-1/submit": answersNext,
    });
    const host = open("/puzzles/battle?id=b-1");
    const board = await screen.findByTestId(puzzlesTestid.board);
    const release = await betweenPuzzles(host);
    expect(screen.getByTestId(puzzlesTestid.board)).toBe(board);
    expect(board).toHaveAttribute("data-puzzle", "rush-0");
    expect(screen.getByTestId(puzzlesTestid.battleRival)).toHaveTextContent("Ann#2: 4 solved");
    expect(screen.queryByTestId(puzzlesTestid.loading)).toBeNull();
    release();
    await waitFor(() => {
      expect(board).toHaveAttribute("data-puzzle", "rush-1");
    });
  });
});

describe("R9308000 a Rush's next puzzle newer than the page", () => {
  const RUNNING = "/assets/index-old.js";
  const DEPLOYED = "/assets/index-new.js";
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

  /** A run whose second puzzle is of a version no build carries, with `entry` deployed. */
  function newerNext(entry: string): StubServer {
    return serve({
      "GET /version.json": () => ({ status: 200, body: { entry } }),
      "POST /api/puzzles/rush/run-1/submit": () => ({ status: 200, body: moved({ k: 1, score: 1, puzzle: puzzleFixture("rush-1", { catalogVersion: "v99.0.0" }) }) }),
    });
  }

  /**
   * Submits the first puzzle and waits out each step to the newer one: the run's read, the puzzle's start, its board,
   * the Submit's answer, then the deployed version's read. One default wait over the whole chain runs out on a busy
   * machine though every step comes, so each step has its own.
   */
  async function submitToNewer(server: StubServer, host: PuzzleHost): Promise<void> {
    await waitFor(() => {
      expect(server.to("GET", "/api/puzzles/rush/run-1")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(host.started()).toEqual(["rush-0"]);
    });
    await screen.findByTestId(puzzlesTestid.board);
    await submit();
    await waitFor(() => {
      expect(server.to("POST", "/api/puzzles/rush/run-1/submit")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(server.to("GET", "/version.json")).toHaveLength(1);
    });
  }

  it("R9308000 a Rush's next puzzle newer than the page reloads once, at the run's address", async () => {
    const server = newerNext(DEPLOYED);
    const host = open("/puzzles/rush?run=run-1");
    await submitToNewer(server, host);
    expect(await screen.findByTestId(puzzlesTestid.updating)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    expect(reloaded).toHaveBeenCalledTimes(1);
    expect(window.location.pathname + window.location.search).toBe("/puzzles/rush?run=run-1");
    expect(host.started()).toEqual(["rush-0"]);
  });

  it("R9308000 with no newer build a Rush's next puzzle offers Reload, and Leave still asks", async () => {
    const server = newerNext(RUNNING);
    const host = open("/puzzles/rush?run=run-1");
    await submitToNewer(server, host);
    expect(await screen.findByTestId(puzzlesTestid.outdated)).toBeInTheDocument();
    expect(screen.getByTestId(puzzlesTestid.outdatedReload)).toBeInTheDocument();
    expect(reloaded).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    expect(await screen.findByTestId(puzzlesTestid.leaveDialog)).toBeInTheDocument();
  });
});

describe("R9562000 a Rush keeps the phone's screen on", () => {
  let lock: WakeLockStub;

  beforeEach(() => {
    lock = stubWakeLock();
  });

  afterEach(restoreWakeLock);

  it("R9562000 a Puzzle Rush holds the lock until it ends", async () => {
    const over = { k: 1, score: 1, strikes: 3, puzzle: null, finishedAt: serverNow() };
    serve({ "POST /api/puzzles/rush/run-1/submit": () => ({ status: 200, body: moved(over) }) });
    open("/puzzles/rush");
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
    await settle();
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
    await submit();
    expect(await screen.findByTestId(puzzlesTestid.rushEnd)).toBeInTheDocument();
    await settle();
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(1);
  });

  it("R9562000 a Rush battle's queue holds the lock until it is left or fails", async () => {
    let reply = waiting;
    serve({ [`POST ${QUEUE}`]: () => reply() });
    open("/puzzles/battle");
    const find = await screen.findByTestId(puzzlesTestid.battleFind);
    expect(lock.requests()).toBe(0);
    fireEvent.click(find);
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    await settle();
    expect(lock.live()).toBe(1);
    fireEvent.click(screen.getByTestId(puzzlesTestid.battleQueueLeave));
    expect(await screen.findByTestId(puzzlesTestid.battleLobby)).toBeInTheDocument();
    await settle();
    expect(lock.live()).toBe(0);

    reply = () => refusal(409, "conflict", "you are in a match");
    fireEvent.click(screen.getByTestId(puzzlesTestid.battleFind));
    expect(await screen.findByTestId(puzzlesTestid.retry)).toBeInTheDocument();
    await settle();
    expect(lock.live()).toBe(0);
  });

  it("R9562000 a Rush battle holds the lock until the player's run is over", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let now = battle();
    serve({ "GET /api/puzzles/battles/b-1": () => ({ status: 200, body: now }) });
    open("/puzzles/battle?id=b-1");
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
    await settle();
    expect(lock.requests()).toBe(1);
    expect(lock.live()).toBe(1);
    now = battle({ you: { name: "Me#1", score: 1, strikes: 3, finished: true, runId: "run-1" } });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(RUSH_BATTLE_POLL_MS + 50);
    });
    expect(await screen.findByTestId(puzzlesTestid.battleWait)).toBeInTheDocument();
    await settle();
    expect(lock.live()).toBe(0);
    expect(lock.requests()).toBe(1);
  });
});
