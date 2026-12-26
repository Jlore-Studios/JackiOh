// R9337000: the Puzzles menus draw without the engine or the board; a puzzle waits for both and offers Try again, and
// neither a Rush's clock nor the battle queue starts before both are in. The module's download and the board's import
// are held by the test. R4605000: a board gone after a deploy reloads once.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { shellTestid } from "../auth/testids.ts";
import { testid } from "../game/contract.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { announceAccountChange } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import type { RushRun } from "../net/puzzles.ts";
import { clearReadCache } from "../net/readCache.ts";
import { reloadPage } from "../net/update.ts";
import { at, meBody, signIn, stubServer, type StubServer } from "../test/stubServer.ts";
import { resetPuzzleBoardForTests } from "./boardChunk.ts";
import { puzzleFixture, puzzleHost } from "./test/host.ts";
import { puzzlesTestid } from "./testids.ts";

type Held<T> = { promise: Promise<T>; resolve: (value: T) => void; reject: (cause: Error) => void };

function held<T>(): Held<T> {
  let resolve: (value: T) => void = () => undefined;
  let reject: (cause: Error) => void = () => undefined;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

/** Whether the engine's module has arrived, and the download every `loadWasm()` waits on until it has. */
const engine = vi.hoisted(() => ({ arrived: false, asked: 0, download: null as null | { promise: Promise<void> } }));

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  wasmLoaded: (): boolean => engine.arrived,
  loadWasm: (): Promise<void> => {
    engine.asked += 1;
    return engine.arrived || engine.download === null ? Promise.resolve() : engine.download.promise;
  },
}));

vi.mock("../net/update.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), reloadPage: vi.fn() }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");
const { App } = await import("../main.tsx");

type BoardModule = typeof import("./PuzzleBoard.tsx");
let boardModule: BoardModule;
let download: Held<void>;
/** Each ask for the board's code, held until the test settles it. */
let boardAsks: Held<BoardModule>[] = [];

async function engineArrives(): Promise<void> {
  await act(async () => {
    engine.arrived = true;
    download.resolve();
    await download.promise;
  });
}

/** The held download fails; the next ask starts another, as the real loader does. */
async function engineFails(): Promise<void> {
  const failing = download;
  download = held<void>();
  engine.download = download;
  await act(async () => {
    failing.reject(new Error("Failed to fetch /assets/jackioh_wasm_bg.wasm"));
    await failing.promise.catch(() => undefined);
  });
}

async function boardArrives(): Promise<void> {
  const last = boardAsks.at(-1);
  await act(async () => {
    last?.resolve(boardModule);
    await last?.promise;
  });
}

async function boardFails(cause = new Error("the connection dropped")): Promise<void> {
  const last = boardAsks.at(-1);
  await act(async () => {
    last?.reject(cause);
    await last?.promise.catch(() => undefined);
  });
}

function run(over: Partial<RushRun> = {}): RushRun {
  const now = Date.now();
  return { id: "run-1", rush: "easy", k: 0, score: 3, strikes: 1, now, startedAt: now, deadline: now + 300_000, finishedAt: null, puzzle: puzzleFixture("rush-0"), ...over };
}

function serve(deployed = "/assets/index-new.js", reads: Record<string, unknown> = {}): StubServer {
  return stubServer((call) => {
    const read = reads[`${call.method} ${call.path}`];
    if (read !== undefined) return { status: 200, body: read };
    switch (`${call.method} ${call.path}`) {
      case "GET /version.json":
        return { status: 200, body: { entry: deployed } };
      case "GET /api/auth/me":
        return { status: 200, body: meBody() };
      case "GET /api/puzzles/me":
        return {
          status: 200,
          body: {
            rating: 1000,
            rated: 0,
            battleRating: 1000,
            battleGames: 0,
            solved: { easy: 0, medium: 0, hard: 0 },
            dailies: { easy: 0, medium: 0, hard: 0 },
            rushBest: { easy: 0, medium: 0, hard: 0, mixed: 0 },
            streak: 0,
            hallSolved: 0,
          },
        };
      case "GET /api/puzzles/daily":
        return { status: 200, body: { day: "2026-12-23", puzzles: [] } };
      case "GET /api/puzzles/next":
        return { status: 200, body: { puzzle: puzzleFixture("next-1"), rating: 1000 } };
      case "POST /api/puzzles/rush":
        return { status: 200, body: run() };
      case "GET /api/puzzles/rush/run-1":
        return { status: 200, body: run() };
      case "POST /api/puzzles/battles/queue":
        return { status: 200, body: { battleId: null } };
      case "DELETE /api/puzzles/battles/queue":
        return { status: 204 };
      default:
        return undefined;
    }
  });
}

function open(path: string): void {
  at(path);
  render(<PuzzlesPage hostFactory={puzzleHost().factory} />);
}

const settingUp = (): HTMLElement | null => screen.queryByTestId(puzzlesTestid.loading);
const board = (): HTMLElement | null => screen.queryByTestId(puzzlesTestid.board);
const notice = (): HTMLElement | null => screen.queryByTestId(shellTestid.engineNotice);
const press = (id: string): void => {
  fireEvent.click(screen.getByTestId(id));
};

/** From the hub, the way a player picks a puzzle. */
async function pickInfinite(): Promise<void> {
  open(paths.puzzles);
  fireEvent.click(await screen.findByTestId(puzzlesTestid.infinite));
  await screen.findByTestId(puzzlesTestid.loading);
  await waitFor(() => {
    expect(engine.asked).toBeGreaterThan(0);
    expect(boardAsks.length).toBeGreaterThan(0);
  });
}

beforeAll(async () => {
  boardModule = await import("./PuzzleBoard.tsx");
});

beforeEach(() => {
  download = held<void>();
  engine.arrived = false;
  engine.asked = 0;
  engine.download = download;
  boardAsks = [];
  resetPuzzleBoardForTests(() => {
    const ask = held<BoardModule>();
    boardAsks.push(ask);
    return ask.promise;
  });
  window.localStorage.clear();
  window.sessionStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  signIn();
  announceAccountChange();
  vi.spyOn(console, "error").mockImplementation(() => undefined);
});

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(navigator, "connection");
  document.head.querySelectorAll('script[type="module"]').forEach((el) => el.remove());
  vi.mocked(reloadPage).mockClear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  resetPuzzleBoardForTests();
  at("/");
});

describe("R9337000 a picked puzzle waits for the engine and the board", () => {
  it.each([
    ["the engine", [boardArrives, engineArrives]],
    ["the board", [engineArrives, boardArrives]],
  ] as const)("R9337000 a picked puzzle shows the setup screen, then the board once the engine and the board are both in (%s last)", async (_last, [first, second]) => {
    serve();
    await pickInfinite();
    expect(board()).toBeNull();

    await first();
    expect(settingUp()).not.toBeNull();
    expect(board()).toBeNull();

    await second();
    expect(await screen.findByTestId(puzzlesTestid.board)).toHaveAttribute("data-puzzle", "next-1");
  });

  it("R9337000 a failed engine download shows the notice on the puzzle, and Try again draws the board", async () => {
    serve();
    await pickInfinite();
    await boardArrives();

    await engineFails();
    expect(notice()).not.toBeNull();
    expect(settingUp()).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.leave)).toBeEnabled();

    press(shellTestid.engineNoticeRetry);
    expect(notice()).toBeNull();
    expect(settingUp()).not.toBeNull();
    await engineArrives();
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
  });

  it("R9337000 a failed board download shows the notice on the puzzle, and Try again draws the board", async () => {
    serve();
    await pickInfinite();
    await engineArrives();

    await boardFails();
    expect(notice()).not.toBeNull();
    expect(settingUp()).toBeNull();
    const asks = boardAsks.length;

    press(shellTestid.engineNoticeRetry);
    await waitFor(() => {
      expect(boardAsks).toHaveLength(asks + 1);
    });
    await boardArrives();
    expect(await screen.findByTestId(puzzlesTestid.board)).toBeInTheDocument();
    expect(await screen.findByTestId(testid.endTurn)).toBeInTheDocument();
    expect(reloadPage).not.toHaveBeenCalled();
  });

  it("R9337000 a failed download shows nothing on the menu", async () => {
    serve();
    at(paths.puzzles);
    render(<App />);
    await screen.findByTestId(puzzlesTestid.hub, undefined, { timeout: 5_000 });
    await waitFor(() => {
      expect(engine.asked).toBeGreaterThan(0);
      expect(boardAsks.length).toBeGreaterThan(0);
    });

    await engineFails();
    await boardFails();

    expect(screen.getByTestId(puzzlesTestid.hub)).toBeInTheDocument();
    expect(notice()).toBeNull();
    expect(screen.queryByTestId(shellTestid.engineFailed)).toBeNull();
    expect(screen.queryByTestId(shellTestid.loadFailed)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("R9337000 the notice offers Leave, and a Rush's clock and score stay on the setup screen", async () => {
    serve();
    open(`${paths.puzzlesRush}?run=run-1`);
    // The run is read first; then the setup screen holds its score and clock.
    expect(await screen.findByTestId(puzzlesTestid.rushScore)).toHaveTextContent("3");
    expect(settingUp()).not.toBeNull();
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toBeInTheDocument();
    // The screen can be drawn a moment before its effect asks for the download that fails.
    await waitFor(() => {
      expect(engine.asked).toBeGreaterThan(0);
    });

    await engineFails();
    expect(notice()).not.toBeNull();
    expect(screen.getByTestId(puzzlesTestid.rushScore)).toHaveTextContent("3");
    expect(screen.getByTestId(puzzlesTestid.rushClock)).toBeInTheDocument();

    // R9110000: leaving a live Rush still asks.
    press(puzzlesTestid.leave);
    press(puzzlesTestid.leaveConfirm);
    expect(await screen.findByTestId(puzzlesTestid.rushPicker)).toBeInTheDocument();
  });

  it("R9337000 the menu asks for the board's code once drawn, and not when the browser saves data", async () => {
    serve();
    open(paths.puzzles);
    await screen.findByTestId(puzzlesTestid.hub);
    await waitFor(() => {
      expect(boardAsks).toHaveLength(1);
    });
    cleanup();

    resetPuzzleBoardForTests(() => {
      const ask = held<BoardModule>();
      boardAsks.push(ask);
      return ask.promise;
    });
    boardAsks = [];
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    await pickInfinite();
    // The one ask is the puzzle's, which is made whatever the browser asks.
    expect(boardAsks).toHaveLength(1);
    cleanup();

    boardAsks = [];
    resetPuzzleBoardForTests(() => {
      const ask = held<BoardModule>();
      boardAsks.push(ask);
      return ask.promise;
    });
    open(paths.puzzles);
    await screen.findByTestId(puzzlesTestid.hub);
    expect(boardAsks).toHaveLength(0);
  });
});

describe("R9337000 nothing with a clock starts before a puzzle can be played", () => {
  const starts = (server: StubServer): number => server.to("POST", "/api/puzzles/rush").length;
  const joins = (server: StubServer): number => server.to("POST", "/api/puzzles/battles/queue").length;

  it("R9337000 a Rush is not started, and the battle queue not joined, until the board can be drawn", async () => {
    const server = serve();
    open(paths.puzzlesRush);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    expect(screen.getByTestId(puzzlesTestid.rushStart("easy"))).toHaveAttribute("aria-busy", "true");
    expect(settingUp()).not.toBeNull();
    await engineArrives();
    expect(starts(server)).toBe(0);
    await boardArrives();
    await waitFor(() => {
      expect(starts(server)).toBe(1);
    });
    cleanup();

    // A new page, for the queue.
    engine.arrived = false;
    download = held<void>();
    engine.download = download;
    boardAsks = [];
    resetPuzzleBoardForTests(() => {
      const ask = held<BoardModule>();
      boardAsks.push(ask);
      return ask.promise;
    });
    open(paths.puzzlesBattle);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    expect(screen.getByTestId(puzzlesTestid.battleFind)).toBeDisabled();
    expect(settingUp()).not.toBeNull();
    await boardArrives();
    expect(joins(server)).toBe(0);
    await engineArrives();
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    await waitFor(() => {
      expect(joins(server)).toBe(1);
    });
  });

  it("R9337000 a failed download says so where the Rush is picked, and pressing again retries", async () => {
    const server = serve();
    open(paths.puzzlesRush);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    await engineArrives();
    await boardFails();
    expect(screen.getByRole("alert")).toHaveTextContent("The game didn't load.");
    expect(starts(server)).toBe(0);
    expect(screen.getByTestId(puzzlesTestid.rushStart("easy"))).toBeEnabled();

    press(puzzlesTestid.rushStart("easy"));
    expect(screen.queryByRole("alert")).toBeNull();
    await boardArrives();
    await waitFor(() => {
      expect(starts(server)).toBe(1);
    });
  });

  it("R9337000 Find another opponent joins the queue only once the board can be drawn", async () => {
    const over = {
      id: "b-1",
      kind: "rated",
      state: "over",
      now: Date.now(),
      startsAt: 0,
      deadline: 0,
      you: { name: "You#1", score: 2, strikes: 0, finished: true, runId: "run-1" },
      opponent: { name: "Ann#2", score: 1, strikes: 0, finished: true },
      friendId: null,
      result: "win",
      rating: { before: 1000, after: 1015 },
    };
    const server = serve("/assets/index-new.js", { "GET /api/puzzles/battles/b-1": over });
    open(`${paths.puzzlesBattle}?id=b-1`);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.battleFind));
    expect(screen.getByTestId(puzzlesTestid.battleFind)).toBeDisabled();
    expect(settingUp()).not.toBeNull();
    await engineArrives();
    expect(joins(server)).toBe(0);
    await boardArrives();
    expect(await screen.findByTestId(puzzlesTestid.battleQueue)).toBeInTheDocument();
    await waitFor(() => {
      expect(joins(server)).toBe(1);
    });
  });

  it("R9337000 a player who leaves before the board is in starts no Rush", async () => {
    const server = serve();
    open(paths.puzzlesRush);
    fireEvent.click(await screen.findByTestId(puzzlesTestid.rushStart("easy")));
    press(puzzlesTestid.battleOpen);
    await screen.findByTestId(puzzlesTestid.battleLobby);
    await engineArrives();
    await boardArrives();
    expect(starts(server)).toBe(0);
    expect(window.location.pathname).toBe(paths.puzzlesBattle);
  });
});

describe("R4605000 a board missing from a stale build", () => {
  it("R4605000 a board missing from a stale build reloads the page once", async () => {
    const script = document.createElement("script");
    script.type = "module";
    script.src = "/assets/index-old.js";
    document.head.append(script);
    serve();
    await pickInfinite();
    await engineArrives();
    const gone = new TypeError("Failed to fetch dynamically imported module: /assets/PuzzleBoard-3f9a.js");

    await boardFails(gone);
    await waitFor(() => {
      expect(reloadPage).toHaveBeenCalledTimes(1);
    });

    // The same entry again, as after a reload that changed nothing: the notice stays and the page is left alone.
    const asks = boardAsks.length;
    press(shellTestid.engineNoticeRetry);
    await waitFor(() => {
      expect(boardAsks).toHaveLength(asks + 1);
    });
    await boardFails(gone);
    expect(notice()).not.toBeNull();
    expect(reloadPage).toHaveBeenCalledTimes(1);
  });
});
