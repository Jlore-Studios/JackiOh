// R9974000: a Battlegrounds puzzle on the mode's own screens, on the real module, with the crate's own two puzzles and a
// stubbed server that judges them as the real one does.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgAction, BgPuzzle } from "@jackioh/run";

import { onShopEvent } from "../battlegrounds/shop/events.ts";
import { bgTestid } from "../battlegrounds/testids.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import type { BgAttemptAnswer } from "../net/battlegroundsPuzzles.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { announceAccountChange } from "../net/gate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { reloadPage } from "../net/update.ts";
import { settle } from "../test/settle.ts";
import { setReducedMotion } from "../test/setup.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { battlegrounds } from "../wasm/index.ts";
import cases from "../wire/generated/bgPuzzleVerdict.json";
import { bgBoard } from "./boardChunk.ts";
import { puzzlesTestid } from "./testids.ts";

// jsdom's `location.reload` cannot be replaced, so R9308000's reload is watched through this seam.
vi.mock("../net/update.ts", async (importOriginal) => ({ ...(await importOriginal<Record<string, unknown>>()), reloadPage: vi.fn() }));

const { default: PuzzlesPage } = await import("./PuzzlesPage.tsx");

const BASE = "/api/battlegrounds/puzzles";
const ID = "bg-puzzle-1";

function version(): BgPuzzle["version"] {
  const answer = battlegrounds("puzzleVersion");
  if (answer.answer !== "puzzleVersion") throw new Error("no version");
  return answer.version;
}

/** The fixture's puzzle under this build's version, and its log: the first is solved by it, the second missed with none. */
function puzzleOf(index: 0 | 1): { puzzle: BgPuzzle; log: BgAction[] } {
  const { puzzle, log } = cases[index] as unknown as { puzzle: Omit<BgPuzzle, "version">; log: BgAction[] };
  return { puzzle: { ...puzzle, version: version() }, log };
}

/** The second puzzle with the solver's side of its position changed. */
function posed({ hand, board }: { hand: string[]; board?: string[] }): BgPuzzle {
  const { puzzle } = puzzleOf(1);
  const { position } = puzzle;
  const row = board?.map((id) => ({ id }));
  return { ...puzzle, position: { ...position, hand: hand.map((id) => ({ id })), solver: { ...position.solver, ...(row === undefined ? {} : { board: row }) } } };
}

/** The test id of the card with this id in `where`. */
function cardIn(where: string, id: string): string {
  const testId = screen.getByTestId(where).querySelector<HTMLElement>(`[data-card="${id}"]`)?.dataset["testid"];
  if (testId === undefined) throw new Error(`no ${id} in ${where}`);
  return testId;
}

function judged(puzzle: BgPuzzle, call: Call, over: Partial<BgAttemptAnswer> = {}): BgAttemptAnswer {
  const { log } = call.body as { log: BgAction[] };
  const answer = battlegrounds({ puzzleVerdict: { puzzle, log } });
  if (answer.answer !== "puzzleVerdict") throw new Error(JSON.stringify(answer));
  return {
    verdict: answer.verdict,
    rated: true,
    counted: answer.verdict.solved,
    tooFast: false,
    rating: answer.verdict.solved ? { before: 1040, after: 1062 } : { before: 1040, after: 1021 },
    puzzleRating: { before: 800, after: 779 },
    solved: null,
    ...over,
  };
}

/** One puzzle served for ever, over the routes a test names. */
function serve(puzzle: BgPuzzle, own: Partial<Record<string, (call: Call) => Reply | Promise<Reply>>> = {}): StubServer {
  return stubServer((call) => {
    const mine = own[`${call.method} ${call.path}`]?.(call);
    if (mine !== undefined) return mine;
    switch (`${call.method} ${call.path}`) {
      case "GET /api/auth/me":
        return { status: 200, body: meBody({ battlegroundsOpen: true }) };
      case `GET ${BASE}/next`:
        return { status: 200, body: { puzzle: { id: ID, tier: "easy", rating: 800, puzzle }, rating: 1040 } };
      case `POST ${BASE}/attempts`:
        return { status: 200, body: judged(puzzle, call) };
      default:
        return undefined;
    }
  });
}

async function open(puzzle: BgPuzzle, own?: Parameters<typeof serve>[1]): Promise<StubServer> {
  const server = serve(puzzle, own);
  at("/puzzles/infinite?game=battlegrounds&tier=easy");
  render(<PuzzlesPage />);
  await screen.findByTestId(puzzlesTestid.board);
  // The board listens to its store once its effects have run, which a press does not wait for.
  await settle();
  return server;
}

const press = (id: string): void => {
  fireEvent.click(screen.getByTestId(id));
};
const offered = (): (string | undefined)[] => [...screen.getByTestId(bgTestid.tavern).querySelectorAll<HTMLElement>(".bg-card")].map((card) => card.dataset["card"]);
const held = (): number => screen.getByTestId(bgTestid.hand).querySelectorAll(".bg-card").length;

/** Buys the card for sale numbered `uid`, as a tap and its button do. */
function buy(uid: number): void {
  press(bgTestid.card(uid));
  press(bgTestid.buy);
}

/** Submits, skips through the fight and waits for what is said of it. */
async function submitAndSkip(): Promise<HTMLElement> {
  press(puzzlesTestid.submit);
  fireEvent.click(await screen.findByTestId(bgTestid.skip));
  expect(screen.queryByTestId(puzzlesTestid.result), "not before the fight is seen").toBeNull();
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
  vi.mocked(reloadPage).mockClear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  at("/");
});

describe("R9974000 a Battlegrounds puzzle", () => {
  it("R9974000 draws the goal, the enemy and the next Refresh, with no clock, Ready, Freeze or standings", async () => {
    const { puzzle } = puzzleOf(0);
    await open(puzzle);
    const goal = screen.getByTestId(puzzlesTestid.goal);
    expect(goal).toHaveTextContent("Win the fight with 2 or more Units left");
    expect(goal).toHaveTextContent("The same answer fights 100 times, and every fight must meet the goal.");
    expect(screen.getByTestId(bgTestid.puzzleEnemyCard("units", 1))).toHaveAttribute("data-card", "bg-boulder-fist-ogre");
    expect(screen.queryByTestId(bgTestid.puzzleEnemyCard("units", 2))).toBeNull();
    expect([...screen.getByTestId(bgTestid.puzzleNext).querySelectorAll<HTMLElement>(".bg-card")].map((card) => card.dataset["card"])).toEqual([
      "bg-boulder-fist-ogre",
      "bg-a-wee-whelp",
    ]);
    for (const gone of [bgTestid.clock, bgTestid.ready, bgTestid.freeze, bgTestid.standings, bgTestid.wayOut]) expect(screen.queryByTestId(gone), gone).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Battlegrounds: Easy puzzle");
    // The enemy's cards are numbered apart from the solver's, which each have one place by their number.
    expect(document.querySelectorAll(`[data-testid="${bgTestid.card(1)}"]`)).toHaveLength(1);

    press(bgTestid.refresh);
    expect(offered()).toEqual(["bg-boulder-fist-ogre", "bg-a-wee-whelp"]);
    expect(screen.getByTestId(bgTestid.puzzleNextNone)).toBeInTheDocument();
    expect(screen.getByTestId(bgTestid.refresh)).toBeDisabled();
  });

  it("R9974000 names the enemy's hero, Health and tier, and each of their cards whole", async () => {
    await open(puzzleOf(1).puzzle);
    const enemy = within(screen.getByTestId(bgTestid.puzzleEnemy)).getByTestId(bgTestid.standing(1));
    expect(enemy).toHaveTextContent("Mr. Vanilla");
    expect(enemy).toHaveTextContent("20 Health");
    expect(enemy).toHaveTextContent("Tier 2");
    const names = [1, 2, 3].map((lane) => within(screen.getByTestId(bgTestid.puzzleEnemyCard("units", lane))).getByRole("button").getAttribute("aria-label") ?? "");
    expect(names[0]).toMatch(/^A Wee Whelp, Tier \d, 2 Attack, 4 Health/u);
    expect(names[1]).toMatch(/^Litter Runt, /u);
    expect(names[2]).toMatch(/^A Wee Whelp, /u);
    expect(screen.queryByTestId(bgTestid.puzzleEnemyCard("units", 4))).toBeNull();
  });

  it("R9974000 aims the hero power and a spell, sets a Trap, moves a Unit and sells one, each a move of the line sent", async () => {
    const server = await open(posed({ hand: ["bg-fortify", "bg-explosive-trap"] }));
    const [ogre, whelp] = [cardIn(bgTestid.zone("units", 1), "bg-boulder-fist-ogre"), cardIn(bgTestid.zone("units", 2), "bg-a-wee-whelp")];
    const label = (card: string): string => within(screen.getByTestId(card)).getByRole("button").getAttribute("aria-label") ?? "";

    press(bgTestid.power);
    expect(screen.getByTestId(puzzlesTestid.undo), "aimed at nothing yet").toBeDisabled();
    press(whelp);
    expect(label(whelp)).toContain("5 Attack, 7 Health");

    press(cardIn(bgTestid.hand, "bg-fortify"));
    press(bgTestid.cast);
    press(ogre);
    expect(label(ogre)).toContain("4 Attack, 9 Health");

    press(cardIn(bgTestid.hand, "bg-explosive-trap"));
    press(bgTestid.zone("backrow", 2));
    expect(cardIn(bgTestid.zone("backrow", 2), "bg-explosive-trap")).toBeTruthy();

    press(ogre);
    press(bgTestid.zone("units", 4));
    expect(within(screen.getByTestId(bgTestid.zone("units", 4))).getByTestId(ogre)).toBeTruthy();

    // Moved within its row it is still the chosen one, as in any shop: a press puts it down.
    press(ogre);
    press(whelp);
    press(bgTestid.sell);
    expect(screen.queryByTestId(whelp)).toBeNull();
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
    press(puzzlesTestid.submit);
    await waitFor(() => {
      expect(server.to("POST", `${BASE}/attempts`).map(({ body }) => (body as { log: BgAction[] }).log.length)).toEqual([5]);
    });
  });

  it("R9974000 with every lane taken a spell is still cast, and a Unit is refused in the engine's words", async () => {
    const full = ["bg-boulder-fist-ogre", "bg-a-wee-whelp", "bg-litter-runt", "bg-boulder-fist-ogre", "bg-a-wee-whelp"];
    const puzzle = posed({ hand: ["bg-the-coin", "bg-spikey-steven"], board: full });
    await open(puzzle);
    press(cardIn(bgTestid.hand, "bg-the-coin"));
    press(bgTestid.cast);
    expect(screen.getByTestId(bgTestid.gold)).toHaveTextContent("10 gold");
    press(puzzlesTestid.undo);

    const steven = cardIn(bgTestid.hand, "bg-spikey-steven");
    press(steven);
    press(cardIn(bgTestid.zone("units", 1), "bg-boulder-fist-ogre"));
    const refused = battlegrounds({ puzzleTurn: { puzzle, log: [{ type: "play", uid: Number(screen.getByTestId(steven).dataset["uid"]), lane: 1 }] } });
    if (refused.answer !== "refused") throw new Error("taken");
    expect(refused.refusal).toBe("action 0: That lane is taken.");
    expect(screen.getByTestId(bgTestid.refusal).textContent, "the sentence alone, which the translations have").toBe("That lane is taken.");
    expect(screen.getByTestId(puzzlesTestid.undo), "a refused move is no move").toBeDisabled();
  });

  it("R9974000 a solve plays its fight, then says so and moves the rating", async () => {
    const { puzzle, log } = puzzleOf(0);
    const server = await open(puzzle);
    buy(3);
    press(bgTestid.refresh);
    buy(4);
    press(bgTestid.card(6));
    press(bgTestid.zone("units", 3));
    fireEvent.click(await screen.findByTestId(bgTestid.findCard(7)));
    press(bgTestid.card(7));
    press(bgTestid.zone("units", 4));
    const result = await submitAndSkip();
    const sent = server.to("POST", `${BASE}/attempts`)[0]?.body as { puzzleId: string; version: unknown; log: BgAction[] };
    expect(sent.puzzleId).toBe(ID);
    expect(sent.version).toEqual(puzzle.version);
    expect(sent.log.map(({ type }) => type)).toEqual(log.map(({ type }) => type));
    expect(result).toHaveAttribute("data-solved", "true");
    expect(result).toHaveTextContent("Solved!");
    expect(result).toHaveTextContent("100 of 100 fights met the goal.");
    expect(screen.getByTestId(puzzlesTestid.resultRating)).toHaveTextContent("1,040 to 1,062 (+22)");
    press(puzzlesTestid.next);
    await waitFor(() => {
      expect(server.to("GET", `${BASE}/next`)).toHaveLength(2);
    });
    await waitFor(() => {
      expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    });
    expect(held()).toBe(0);
  });

  it("R9974000 a miss plays a fight that missed and counts the fights won", async () => {
    const { puzzle } = puzzleOf(1);
    await open(puzzle);
    press(puzzlesTestid.submit);
    const fight = await screen.findByTestId(bgTestid.battle);
    expect(fight).toHaveTextContent("The fight against The enemy");
    expect(screen.queryByTestId(bgTestid.standings)).toBeNull();
    press(bgTestid.skip);
    expect(screen.getByTestId(bgTestid.battle)).not.toHaveTextContent("You won the fight");
    fireEvent.click(await screen.findByTestId(bgTestid.next));
    const result = await screen.findByTestId(puzzlesTestid.result);
    expect(result).toHaveAttribute("data-solved", "false");
    expect(result).toHaveTextContent("You won 58 of 100 fights.");

    press(puzzlesTestid.resultView);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    press(puzzlesTestid.openResult);
    press(puzzlesTestid.again);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.openResult)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.submit)).toBeEnabled();
  });

  it("R9974000 Undo takes back one move and Reset all of them, and neither is told as a sale", async () => {
    const heard: string[] = [];
    const stop = onShopEvent(({ type }) => heard.push(type));
    await open(puzzleOf(0).puzzle);
    for (const id of [puzzlesTestid.undo, puzzlesTestid.reset]) expect(screen.getByTestId(id)).toBeDisabled();
    buy(3);
    press(bgTestid.refresh);
    expect(heard).toEqual(["open", "buy", "refresh"]);
    press(puzzlesTestid.undo);
    expect(offered()).toEqual([]);
    expect(held()).toBe(1);
    expect(screen.getByTestId(bgTestid.puzzleNext).querySelectorAll(".bg-card")).toHaveLength(2);
    press(puzzlesTestid.undo);
    expect(offered()).toEqual(["bg-boulder-fist-ogre"]);
    expect(held()).toBe(0);
    buy(3);
    press(bgTestid.refresh);
    press(bgTestid.card(4));
    press(puzzlesTestid.reset);
    expect(offered()).toEqual(["bg-boulder-fist-ogre"]);
    expect(screen.queryByTestId(bgTestid.buy), "what was chosen is put down").toBeNull();
    expect(screen.getByTestId(puzzlesTestid.undo)).toBeDisabled();
    expect(heard).toEqual(["open", "buy", "refresh", "buy", "refresh"]);
    stop();
  });

  it("R9974000 the solution is played a move at a time, after an attempt and for an account alone", async () => {
    const { puzzle, log } = puzzleOf(0);
    const server = await open(puzzle, { [`GET ${BASE}/${ID}/solution`]: () => ({ status: 200, body: { puzzleId: ID, log, told: [], why: "" } }) });
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    const result = await submitAndSkip();
    expect(result).toHaveAttribute("data-solved", "false");
    press(puzzlesTestid.solution);
    const step = await screen.findByTestId(puzzlesTestid.solutionStep);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    for (const id of [puzzlesTestid.undo, puzzlesTestid.submit, bgTestid.refresh]) expect(screen.getByTestId(id)).toBeDisabled();
    const told = [];
    for (const played of log.keys()) {
      fireEvent.click(step);
      const said = screen.getByTestId(puzzlesTestid.solution);
      expect(said).toHaveTextContent(`The solution: move ${String(played + 1)} of ${String(log.length)}`);
      told.push(said.querySelector("strong")?.textContent);
    }
    expect(told.slice(0, 2)).toEqual(["Buy Boulder Fist Ogre", "Refresh"]);
    expect(told.every((words) => words !== "" && !/\{|undefined/u.test(words ?? ""))).toBe(true);
    expect(step).toBeDisabled();
    press(puzzlesTestid.solutionDone);
    expect(screen.queryByTestId(puzzlesTestid.solutionStep)).toBeNull();
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(offered()).toEqual(["bg-boulder-fist-ogre"]);
    expect(screen.getByTestId(puzzlesTestid.submit)).toBeEnabled();
    expect(server.to("GET", `${BASE}/${ID}/solution`)).toHaveLength(1);
    cleanup();

    window.localStorage.clear();
    announceAccountChange();
    await open(puzzle);
    await submitAndSkip();
    expect(screen.queryByTestId(puzzlesTestid.solution)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.signIn)).toBeInTheDocument();
  });

  it("R9974000 the solution's start, its end and Try again each put down what was chosen or aimed", async () => {
    const { log } = puzzleOf(1);
    await open(posed({ hand: ["bg-fortify"] }), { [`GET ${BASE}/${ID}/solution`]: () => ({ status: 200, body: { puzzleId: ID, log, told: [], why: "" } }) });
    const spell = cardIn(bgTestid.hand, "bg-fortify");
    const chosen = (): boolean => screen.getByTestId(spell).dataset["selected"] === "true";
    await submitAndSkip();
    press(puzzlesTestid.resultView);

    press(spell);
    expect(chosen()).toBe(true);
    press(puzzlesTestid.openResult);
    press(puzzlesTestid.solution);
    await screen.findByTestId(puzzlesTestid.solutionStep);
    expect(chosen(), "the solution's start").toBe(false);

    press(spell);
    expect(chosen()).toBe(true);
    press(puzzlesTestid.solutionDone);
    expect(chosen(), "the solution's end").toBe(false);

    await submitAndSkip();
    press(puzzlesTestid.resultView);
    press(bgTestid.power);
    expect(screen.getByTestId(bgTestid.cancel)).toBeInTheDocument();
    press(puzzlesTestid.openResult);
    press(puzzlesTestid.again);
    expect(screen.queryByTestId(bgTestid.cancel), "Try again").toBeNull();
  });

  it("R9974000 a send that failed claims no verdict and is sent again with its key", async () => {
    const { puzzle } = puzzleOf(1);
    let down = true;
    const server = await open(puzzle, {
      [`POST ${BASE}/attempts`]: (call) => (down ? refusal(500, "internal", "down") : { status: 200, body: judged(puzzle, call) }),
    });
    press(puzzlesTestid.submit);
    const failed = await screen.findByTestId(puzzlesTestid.result);
    expect(failed).toHaveTextContent("Your answer wasn't sent");
    expect(failed).not.toHaveAttribute("data-solved");
    expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
    down = false;
    press(puzzlesTestid.resultResend);
    fireEvent.click(await screen.findByTestId(bgTestid.skip));
    fireEvent.click(await screen.findByTestId(bgTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.result)).toHaveAttribute("data-solved", "false");
    const keys = server.to("POST", `${BASE}/attempts`).map(({ headers }) => headers["idempotency-key"]);
    expect(keys).toHaveLength(2);
    expect(keys[0]).toBeTruthy();
    expect(keys[1]).toBe(keys[0]);
  });

  it("R9974000 a try sent again after the board was played on shows the fight of the moves sent, and keeps the board", async () => {
    const { puzzle } = puzzleOf(0);
    // What the empty line's fight looks like when its first send is answered.
    await open(puzzle);
    press(puzzlesTestid.submit);
    fireEvent.click(await screen.findByTestId(bgTestid.skip));
    const emptyLine = screen.getByTestId(bgTestid.battle).textContent;
    cleanup();

    let down = true;
    const server = await open(puzzle, {
      [`POST ${BASE}/attempts`]: (call) => (down ? refusal(500, "internal", "down") : { status: 200, body: judged(puzzle, call) }),
    });
    press(puzzlesTestid.submit);
    await screen.findByTestId(puzzlesTestid.result);
    press(puzzlesTestid.resultView);
    buy(3);
    press(bgTestid.refresh);
    buy(4);
    press(bgTestid.card(6));
    press(bgTestid.zone("units", 3));
    fireEvent.click(await screen.findByTestId(bgTestid.findCard(7)));
    press(bgTestid.card(7));
    press(bgTestid.zone("units", 4));
    down = false;
    press(puzzlesTestid.openResult);
    press(puzzlesTestid.resultResend);
    fireEvent.click(await screen.findByTestId(bgTestid.skip));
    expect(screen.getByTestId(bgTestid.battle).textContent).toBe(emptyLine);
    fireEvent.click(await screen.findByTestId(bgTestid.next));
    const result = await screen.findByTestId(puzzlesTestid.result);
    expect(result).toHaveAttribute("data-solved", "false");
    expect(result).toHaveTextContent("0 of 100 fights met the goal.");
    expect(server.to("POST", `${BASE}/attempts`).map(({ body }) => (body as { log: BgAction[] }).log)).toEqual([[], []]);

    press(puzzlesTestid.resultView);
    expect(screen.getByTestId(bgTestid.zone("units", 4)).querySelectorAll(".bg-card"), "the board keeps what was played on it").toHaveLength(1);
    expect(screen.getByTestId(puzzlesTestid.undo)).toBeEnabled();
  });

  it("R9974000 a solution that comes in while another try is out is still there after that try's fight", async () => {
    const { puzzle, log } = puzzleOf(0);
    let solution: (reply: Reply) => void = () => undefined;
    let verdict: (() => void) | null = null;
    let tries = 0;
    await open(puzzle, {
      [`GET ${BASE}/${ID}/solution`]: () => new Promise<Reply>((resolve) => (solution = resolve)),
      [`POST ${BASE}/attempts`]: (call) => {
        const reply: Reply = { status: 200, body: judged(puzzle, call) };
        tries += 1;
        return tries === 1 ? reply : new Promise<Reply>((resolve) => (verdict = () => resolve(reply)));
      },
    });
    await submitAndSkip();
    press(puzzlesTestid.solution);
    press(puzzlesTestid.resultView);
    press(puzzlesTestid.submit);
    await waitFor(() => {
      expect(verdict).not.toBeNull();
    });
    solution({ status: 200, body: { puzzleId: ID, log, told: [], why: "" } });
    fireEvent.click(await screen.findByTestId(puzzlesTestid.solutionStep));
    (verdict as (() => void) | null)?.();
    fireEvent.click(await screen.findByTestId(bgTestid.skip));
    fireEvent.click(await screen.findByTestId(bgTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.solution)).toHaveTextContent(`The solution: move 1 of ${String(log.length)}`);
    press(puzzlesTestid.solutionDone);
    expect(screen.getByTestId(puzzlesTestid.submit)).toBeEnabled();
  });

  it("R9974000 a solution that comes in during another try's fight waits for that fight, and leaves the board playable", async () => {
    const { puzzle, log } = puzzleOf(0);
    let solution: (reply: Reply) => void = () => undefined;
    await open(puzzle, { [`GET ${BASE}/${ID}/solution`]: () => new Promise<Reply>((resolve) => (solution = resolve)) });
    await submitAndSkip();
    press(puzzlesTestid.solution);
    press(puzzlesTestid.resultView);
    buy(3);
    press(puzzlesTestid.submit);
    await screen.findByTestId(bgTestid.skip);
    solution({ status: 200, body: { puzzleId: ID, log, told: [], why: "" } });
    await settle();
    fireEvent.click(screen.getByTestId(bgTestid.skip));
    fireEvent.click(await screen.findByTestId(bgTestid.next));
    expect(await screen.findByTestId(puzzlesTestid.solution)).toHaveTextContent(`The solution: move 0 of ${String(log.length)}`);
    expect(offered(), "from the opening").toEqual(["bg-boulder-fist-ogre"]);
    press(puzzlesTestid.solutionStep);
    expect(screen.getByTestId(puzzlesTestid.solution)).toHaveTextContent(`The solution: move 1 of ${String(log.length)}`);
    press(puzzlesTestid.solutionDone);
    expect(screen.queryByTestId(puzzlesTestid.result)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.submit)).toBeEnabled();
    buy(3);
    expect(screen.getByTestId(puzzlesTestid.undo)).toBeEnabled();
  });

  it("R9974000 a puzzle whose rules have changed says so and offers the next", async () => {
    await open(puzzleOf(1).puzzle, { [`POST ${BASE}/attempts`]: () => refusal(409, "conflict", "The rules have changed.") });
    press(puzzlesTestid.submit);
    expect(await screen.findByTestId(puzzlesTestid.resultNote)).toHaveTextContent("The cards have changed since this puzzle was made");
    expect(screen.queryByTestId(puzzlesTestid.resultResend)).toBeNull();
    expect(screen.getByTestId(puzzlesTestid.next)).toBeEnabled();
  });

  it("R9974000 a puzzle of other content loads the newer build or says so", async () => {
    const { puzzle } = puzzleOf(0);
    serve({ ...puzzle, version: { ...puzzle.version, content: "another" } });
    at("/puzzles/infinite?game=battlegrounds&tier=easy");
    render(<PuzzlesPage />);
    expect(await screen.findByTestId(puzzlesTestid.outdated)).toBeInTheDocument();
    expect(screen.queryByTestId(puzzlesTestid.board)).toBeNull();
    press(puzzlesTestid.outdatedReload);
    expect(reloadPage).toHaveBeenCalledTimes(1);
  });
});

