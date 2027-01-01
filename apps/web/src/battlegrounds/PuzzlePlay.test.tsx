// One Battlegrounds puzzle played (§18.15), with a stubbed server and the real engine (the R9971003 fixtures): the enemy
// in sight, every kind of move by taps on the shop's own screen, refusals in the engine's words, Undo and Restart until
// Submit, the verdict over the puzzle's seeds, and a missed fight to watch.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgAction, BgPuzzle, BgPuzzleVerdict } from "@jackioh/run";

import { resetLocaleForTests } from "../i18n/i18n.ts";
import { noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { navigate, paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { at, meBody, signIn, stubServer, type StubServer } from "../test/stubServer.ts";
import { battlegrounds } from "../wasm/index.ts";
import verdicts from "../wire/generated/bgPuzzleVerdict.json";
import { bgTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await import("./BattlegroundsRoutes.tsx");
await import("./PuzzlePlay.tsx");

const SLOW = { timeout: 10000 };

type Fixture = { puzzle: Omit<BgPuzzle, "version">; log: BgAction[]; verdict: BgPuzzleVerdict };
const fixtures = verdicts as unknown as [Fixture, Fixture];

/** A fixture's puzzle, stamped with this build's version so its judge answers; the draw-decided one by default. */
function puzzle(fixture: Fixture = fixtures[1]): BgPuzzle {
  const stamped = battlegrounds("puzzleVersion");
  if (stamped.answer !== "puzzleVersion") throw new Error("no version");
  return { ...fixture.puzzle, version: stamped.version };
}

/** The draw-decided puzzle with the solver's side of its position changed. */
function posed({ hand, board }: { hand: string[]; board?: string[] }): BgPuzzle {
  const made = puzzle();
  const { position } = made;
  const row = board?.map((id) => ({ id }));
  return { ...made, position: { ...position, hand: hand.map((id) => ({ id })), solver: { ...position.solver, ...(row === undefined ? {} : { board: row }) } } };
}

function serve(answer: BgPuzzle): StubServer {
  return stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true }) };
    if (call.path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    if (call.path === "/api/battlegrounds/puzzles/next") {
      return { status: 200, body: { puzzle: { id: "p", tier: "easy", rating: 1000, puzzle: answer }, rating: 1500 } };
    }
    return undefined;
  });
}

async function open(answer: BgPuzzle): Promise<StubServer> {
  const server = serve(answer);
  signIn();
  at(`${paths.battlegroundsPuzzles}?tier=easy`);
  const { rerender } = render(<App />);
  await screen.findByTestId(bgTestid.puzzleGoal, undefined, SLOW);
  // The screen listens to the puzzle's store from a passive effect, a task after it paints. React runs those before
  // it renders again, so the first tap is always heard.
  rerender(<App />);
  return server;
}

const got = (testId: string): HTMLElement => screen.getByTestId(testId);
const tap = (testId: string): void => {
  fireEvent.click(got(testId));
};
const moves = (): string => got(bgTestid.puzzleMoves).textContent ?? "";

/** The card with this id in `where`, by its test id. */
function cardIn(where: string, id: string): string {
  const card = got(where).querySelector<HTMLElement>(`[data-card="${id}"]`);
  if (card?.dataset["testid"] === undefined) throw new Error(`no ${id} in ${where}`);
  return card.dataset["testid"];
}

/** The taps that ask for `action`. */
function enter(action: BgAction): void {
  switch (action.type) {
    case "buy":
      tap(bgTestid.card(action.uid));
      tap(bgTestid.buy);
      return;
    case "refresh":
      tap(bgTestid.refresh);
      return;
    case "play":
      tap(bgTestid.card(action.uid));
      tap(bgTestid.zone("units", action.lane ?? 0));
      return;
    case "pickFind":
      tap(bgTestid.findCard(action.uid));
      return;
    default:
      throw new Error(`no taps for ${action.type}`);
  }
}

/** What the engine says to the last of `log`, without the place it names first. */
function engineRefusal(held: BgPuzzle, log: BgAction[]): string {
  const answer = battlegrounds({ puzzleTurn: { puzzle: held, log } });
  if (answer.answer !== "refused") throw new Error("taken");
  return answer.refusal.replace(/^action \d+: /u, "");
}

function reset(): void {
  window.localStorage.clear();
  window.sessionStorage.clear();
  clearReadCache();
  resetLocaleForTests();
  noteBattlegroundsOpen(null);
}

beforeEach(reset);
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  reset();
  at("/");
});

describe("the Battlegrounds puzzle turn", () => {
  it("shows whom the warband has to beat: hero, Health, tier, and each card in its lane by name", async () => {
    await open(puzzle());
    const enemy = got(bgTestid.puzzleEnemy);
    expect(enemy).toHaveTextContent("Mr. Vanilla");
    expect(enemy).toHaveTextContent("20 Health, 0 Armor");
    expect(enemy).toHaveTextContent("Tier 2");
    const names = [1, 2, 3].map((lane) => within(got(bgTestid.puzzleEnemyZone("units", lane))).getByRole("img").getAttribute("aria-label") ?? "");
    expect(names[0]).toMatch(/^A Wee Whelp, Tier \d, 2 Attack, 4 Health/u);
    expect(names[1]).toMatch(/^Litter Runt, /u);
    expect(names[2]).toMatch(/^A Wee Whelp, /u);
    expect(within(got(bgTestid.puzzleEnemyZone("units", 4))).queryByRole("img")).toBeNull();
    expect(got(bgTestid.puzzleEnemyZone("backrow", 1))).toHaveAttribute("aria-label", "Enemy backrow, lane 1");
  });

  it("names the cards and prices them, and offers nothing a puzzle has not: no Freeze, no Ready", async () => {
    await open(puzzle());
    expect(within(got(bgTestid.tavern)).getByRole("button", { name: /Boulder Fist Ogre, Tier \d, \d+ Attack, \d+ Health.*3 gold/u })).toBeTruthy();
    expect(got(bgTestid.refresh)).toHaveAccessibleName("Refresh, 1 gold");
    expect(got(bgTestid.tierUp)).toHaveAccessibleName(/^To tier 3, \d+ gold$/u);
    expect(screen.queryByTestId(bgTestid.freeze)).toBeNull();
    expect(screen.queryByTestId(bgTestid.ready)).toBeNull();
    expect(screen.getAllByRole("heading", { level: 1 }).map((title) => title.textContent)).toEqual(["Easy puzzle"]);
  });

  it("a whole answer tapped in, a triple and its find among it, is Solved", async () => {
    const [solved] = fixtures;
    await open(puzzle(solved));
    solved.log.forEach((action, index) => {
      enter(action);
      expect(screen.queryByTestId(bgTestid.refusal), JSON.stringify(action)).toBeNull();
      expect(moves()).toMatch(new RegExp(`^${String(index + 1)} move`, "u"));
    });
    tap(bgTestid.puzzleSubmit);
    const verdict = await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);
    expect(verdict).toHaveTextContent("Solved.");
    expect(verdict).toHaveTextContent("Met in 100 of 100 fights.");
  });

  it("aims the hero power and a spell, sets a Trap, moves a Unit and sells one", async () => {
    await open(posed({ hand: ["bg-fortify", "bg-explosive-trap"] }));
    const [ogre, whelp] = [cardIn(bgTestid.zone("units", 1), "bg-boulder-fist-ogre"), cardIn(bgTestid.zone("units", 2), "bg-a-wee-whelp")];
    const label = (card: string): string => within(got(card)).getByRole("button").getAttribute("aria-label") ?? "";

    tap(bgTestid.power);
    expect(moves()).toBe("0 moves");
    tap(whelp);
    expect(moves()).toBe("1 move");
    expect(label(whelp)).toContain("5 Attack, 7 Health");

    tap(cardIn(bgTestid.hand, "bg-fortify"));
    tap(bgTestid.cast);
    tap(ogre);
    expect(moves()).toBe("2 moves");
    expect(label(ogre)).toContain("4 Attack, 9 Health");

    tap(cardIn(bgTestid.hand, "bg-explosive-trap"));
    tap(bgTestid.zone("backrow", 2));
    expect(moves()).toBe("3 moves");
    expect(cardIn(bgTestid.zone("backrow", 2), "bg-explosive-trap")).toBeTruthy();

    tap(ogre);
    tap(bgTestid.zone("units", 4));
    expect(moves()).toBe("4 moves");
    expect(within(got(bgTestid.zone("units", 4))).getByTestId(ogre)).toBeTruthy();

    // Moved within its row it is still the chosen one, as in any shop: a press puts it down.
    tap(ogre);
    tap(whelp);
    tap(bgTestid.sell);
    expect(moves()).toBe("5 moves");
    expect(screen.queryByTestId(whelp)).toBeNull();
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
  });

  it("with every lane taken a spell is still cast, and a Unit is refused by the engine", async () => {
    const full = ["bg-boulder-fist-ogre", "bg-a-wee-whelp", "bg-litter-runt", "bg-boulder-fist-ogre", "bg-a-wee-whelp"];
    const held = posed({ hand: ["bg-the-coin", "bg-spikey-steven"], board: full });
    await open(held);
    tap(cardIn(bgTestid.hand, "bg-the-coin"));
    tap(bgTestid.cast);
    expect(moves()).toBe("1 move");
    expect(got(bgTestid.gold)).toHaveTextContent("10 gold");
    tap(bgTestid.puzzleUndo);

    const steven = cardIn(bgTestid.hand, "bg-spikey-steven");
    tap(steven);
    tap(cardIn(bgTestid.zone("units", 1), "bg-boulder-fist-ogre"));
    const play: BgAction = { type: "play", uid: Number(got(steven).dataset["uid"]), lane: 1 };
    expect(got(bgTestid.refusal)).toHaveTextContent(engineRefusal(held, [play]));
    expect(moves()).toBe("0 moves");
  });

  it("refuses a spent refresh in the engine's words, changing nothing", async () => {
    await open(puzzle());
    expect(got(bgTestid.puzzleGoal)).toHaveTextContent("Win every fight.");
    tap(bgTestid.refresh);
    expect(moves()).toBe("1 move");
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
    tap(bgTestid.refresh);
    expect(got(bgTestid.refusal).textContent).toBe("This puzzle has no other shop to show.");
    expect(moves()).toBe("1 move");
  });

  it("Undo and Restart work before Submit and freeze after, when the shop is closed", async () => {
    await open(puzzle());
    expect(got(bgTestid.puzzleUndo)).toBeDisabled();
    expect(got(bgTestid.puzzleRestart)).toBeDisabled();
    const ware = cardIn(bgTestid.tavern, "bg-boulder-fist-ogre");
    tap(ware);
    tap(bgTestid.buy);
    tap(bgTestid.refresh);
    expect(moves()).toBe("2 moves");
    tap(bgTestid.puzzleUndo);
    expect(moves()).toBe("1 move");
    expect(within(got(bgTestid.hand)).getByTestId(ware)).toBeTruthy();
    tap(bgTestid.refresh);
    tap(bgTestid.puzzleRestart);
    expect(moves()).toBe("0 moves");
    expect(within(got(bgTestid.tavern)).getByTestId(ware)).toBeTruthy();

    tap(bgTestid.refresh);
    tap(bgTestid.puzzleSubmit);
    await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);
    expect(got(bgTestid.puzzleUndo)).toBeDisabled();
    expect(got(bgTestid.puzzleRestart)).toBeDisabled();
    expect(screen.queryByTestId(bgTestid.shop)).toBeNull();
    expect(got(bgTestid.puzzleEnemy)).toBeTruthy();
  });

  it("Submit judges over the puzzle's seeds, and a fight it did not meet can be watched", async () => {
    const held = puzzle();
    await open(held);
    tap(bgTestid.puzzleSubmit);
    const shown = await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);
    const { verdict } = fixtures[1];
    expect(verdict.solved).toBe(false);
    expect(shown).toHaveTextContent("Not solved.");
    expect(shown).toHaveTextContent(`Met in ${String(verdict.met)} of ${String(verdict.fights)} fights.`);

    tap(bgTestid.puzzleWatch);
    const replay = await screen.findByTestId(bgTestid.puzzleReplay, undefined, SLOW);
    const replayed = battlegrounds({ replayCombat: { input: verdict.watch, seat: "p1" } });
    if (replayed.answer !== "replay") throw new Error("no replay");
    const { winner } = replayed.replay.result;
    expect(winner).not.toBe("p1");
    expect(replay).toHaveTextContent(winner === "draw" ? "The fight was a tie" : "You lost the fight");
    expect(within(replay).getByRole("heading", { name: "The missed fight" })).toBeTruthy();
    const steps = Number(replay.dataset["steps"]);
    expect(steps).toBeGreaterThan(1);
    expect(replay).toHaveTextContent(`Step 1 of ${String(steps)}.`);
    expect(got(bgTestid.puzzleWatchPrev)).toHaveAccessibleName("Previous");
    expect(got(bgTestid.puzzleWatchPrev)).toBeDisabled();
    expect(got(bgTestid.puzzleWatchNext)).toHaveAccessibleName("Next");
    tap(bgTestid.puzzleWatchNext);
    expect(got(bgTestid.puzzleReplay).dataset["step"]).toBe("1");
    tap(bgTestid.puzzleWatchPrev);
    expect(got(bgTestid.puzzleReplay).dataset["step"]).toBe("0");
  });

  it("R10668000 the puzzle is Infinite's, and Submit sends no attempt", async () => {
    const server = await open(puzzle());
    tap(bgTestid.puzzleSubmit);
    await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);
    expect(server.to("GET", "/api/battlegrounds/puzzles/next").map((call) => call.query.get("tier"))).toEqual(["easy"]);
    expect(server.calls.filter((call) => call.method !== "GET" && call.path.startsWith("/api/battlegrounds/"))).toEqual([]);
  });

  it("says why a puzzle of other cards is not played", async () => {
    const other = puzzle();
    serve({ ...other, version: { ...other.version, content: "another" } });
    signIn();
    at(`${paths.battlegroundsPuzzles}?tier=easy`);
    render(<App />);
    expect(await screen.findByTestId(bgTestid.refusal, undefined, SLOW)).toHaveTextContent("This puzzle was made for other Battlegrounds cards than this version has.");
  });

  it("switching tiers starts over: no log, no verdict, no refusal", async () => {
    await open(puzzle());
    tap(bgTestid.refresh);
    expect(moves()).toBe("1 move");
    act(() => {
      navigate(`${paths.battlegroundsPuzzles}?tier=medium`);
    });
    await screen.findByTestId(bgTestid.puzzlePlay("medium"), undefined, SLOW);
    expect(moves()).toBe("0 moves");
    expect(screen.queryByTestId(bgTestid.puzzleVerdict)).toBeNull();
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
  });

  it("signed out, it asks for an account and judges nothing", async () => {
    const server = serve(puzzle());
    at(`${paths.battlegroundsPuzzles}?tier=easy`);
    render(<App />);
    await waitFor(() => expect(window.location.pathname).toBe(paths.login), SLOW);
    expect(server.to("GET", "/api/battlegrounds/puzzles/next")).toEqual([]);
  });
});
