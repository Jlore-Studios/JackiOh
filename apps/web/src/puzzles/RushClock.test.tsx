// #9823: a Rush's last 30 seconds warn as a turn clock's do (R439, R506), with one buzz a run (R6125000) however many
// puzzles it deals. The queue's clock counts up to nothing, so it stays silent.

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { testid } from "../game/contract.ts";
import { announceAccountChange } from "../net/gate.ts";
import type { RushAnswer, RushBattle, RushRun } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { queueClock } from "../shell/QueueBanner.tsx";
import { pass, TEN_TICKS, watchAlarm, type AlarmWatch } from "../test/deadlineAlarm.ts";
import { readSheet, setVisibility } from "../test/setup.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { loadPuzzleBoard } from "./boardChunk.ts";
import { puzzleFixture, puzzleHost } from "./test/host.ts";
import { puzzlesTestid } from "./testids.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()) }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

/** The server's clock, an hour ahead of this device's. */
const serverNow = (): number => Date.now() + 3_600_000;

let alarm: AlarmWatch;

beforeAll(async () => {
  await loadPuzzleBoard();
});

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  signIn();
  announceAccountChange();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  alarm = watchAlarm();
});

afterEach(() => {
  cleanup();
  alarm.restore();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  at("/");
});

/**
 * Opens `path` on a run ending in `ms`. Each answer deals the next puzzle, `lateMs` on its way, so it tells the
 * deadline that much later.
 */
async function open(path: string, ms: number, lateMs = 0): Promise<void> {
  const deadline = serverNow() + ms;
  const startedAt = serverNow();
  let k = 0;
  const run = (late = 0): RushRun => ({ id: "run-1", rush: "easy", k, score: k, strikes: 0, now: serverNow() - late, startedAt, deadline, finishedAt: null, puzzle: puzzleFixture(`rush-${String(k)}`) });
  const battle = (): RushBattle => ({
    id: "b-1",
    kind: "rated",
    state: "playing",
    now: serverNow(),
    startsAt: startedAt,
    deadline,
    you: { name: "Me#1", score: k, strikes: 0, finished: false, runId: "run-1" },
    opponent: { name: "Ann#2", score: 0, strikes: 0, finished: false },
    friendId: null,
    result: null,
    rating: null,
  });
  stubServer((call) => {
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody() };
      case "GET /api/puzzles/rush/run-1":
        return { status: 200, body: run() };
      case "GET /api/puzzles/battles/b-1":
        return { status: 200, body: battle() };
      case "POST /api/puzzles/rush/run-1/submit": {
        k += 1;
        const answer: RushAnswer = { ...run(lateMs), verdict: { solved: true, reason: "judged" }, tooFast: false };
        return { status: 200, body: answer };
      }
      default:
        return undefined;
    }
  });
  at(path);
  render(<PuzzlesPage hostFactory={puzzleHost().factory} />);
  await onBoard("rush-0");
}

async function onBoard(puzzle: string): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", puzzle);
  });
}

async function answer(next: string): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(testid.endTurn)).toBeEnabled();
  });
  fireEvent.click(screen.getByTestId(testid.endTurn));
  await onBoard(next);
}

const twice = (beats: readonly string[]): string[] => beats.filter((beat, index) => beats.indexOf(beat) !== index);

describe("a Rush's warning", () => {
  it("R506 beats through the last 30 seconds, heartbeats and then ten ticks", async () => {
    await open("/puzzles/rush?run=run-1", 33_000);
    await pass(33_500);
    expect(alarm.beats()).toEqual([...Array.from({ length: 20 }, () => "heartbeat"), ...TEN_TICKS]);
    expect(screen.getByTestId(puzzlesTestid.rushClock).dataset["urgent"]).toBe("true");
  });

  it("R506 beats in a hidden tab too", async () => {
    await open("/puzzles/rush?run=run-1", 13_000);
    setVisibility("hidden");
    await pass(14_000, 1_000);
    expect(alarm.beats().filter((beat) => beat !== "heartbeat")).toEqual(TEN_TICKS);
  });

  it.each([
    ["a Rush", "/puzzles/rush?run=run-1"],
    ["a Rush battle", "/puzzles/battle?id=b-1"],
  ])("R6125000 %s that deals more puzzles in its last 10 seconds buzzes once and sounds no second twice", async (_what, path) => {
    await open(path, 13_000, 1_500);
    await pass(3_250);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    await answer("rush-1");
    await pass(3_000);
    await answer("rush-2");
    await pass(9_000);
    expect(alarm.vibrate).toHaveBeenCalledTimes(1);
    const ticks = alarm.beats().filter((beat) => beat !== "heartbeat");
    expect(twice(ticks)).toEqual([]);
    expect(ticks).toContain("clockTick 10");
    expect(alarm.sounded()).toHaveLength(1);
  });

  it("R5633000 leaving the run cuts its beats", async () => {
    await open("/puzzles/rush?run=run-1", 9_000);
    await pass(2_000);
    const before = alarm.beats().length;
    expect(before).toBeGreaterThan(0);
    fireEvent.click(screen.getByTestId(puzzlesTestid.leave));
    fireEvent.click(screen.getByTestId(puzzlesTestid.leaveConfirm));
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    });
    expect(alarm.sounded()[0]?.close).toHaveBeenCalledTimes(1);
    const left = alarm.beats().length;
    await pass(8_000);
    expect(alarm.beats()).toHaveLength(left);
  });
});

describe("the audit of the other clocks", () => {
  it("the queue's clock counts up from what has passed, with no deadline to warn of", () => {
    expect([0, 1_999, 61_000].map(queueClock)).toEqual(["0:00", "0:01", "1:01"]);
    expect(readSheet("src/shell/QueueBanner.tsx")).not.toMatch(/deadline|DeadlineAlarm|useTurnClockAlarm|useRopeBuzz|playSfx/i);
  });
});
