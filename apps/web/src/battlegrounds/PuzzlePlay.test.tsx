// One Battlegrounds puzzle played (§18.15), with a stubbed server and the real engine (the R9971003 fixtures): the
// turn's refusals in words with Undo and Restart until Submit, Submit's verdict over the puzzle's seeds, and a missed
// fight to watch.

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

const SLOW = { timeout: 10000 };

type Fixture = { puzzle: Omit<BgPuzzle, "version">; log: BgAction[]; verdict: BgPuzzleVerdict };
const fixtures = verdicts as unknown as [Fixture, Fixture];

/** The draw-decided puzzle, stamped with this build's version so its judge answers. */
function puzzle(): BgPuzzle {
  const stamped = battlegrounds("puzzleVersion");
  if (stamped.answer !== "puzzleVersion") throw new Error("no version");
  return { ...fixtures[1].puzzle, version: stamped.version };
}

function serve(answer: BgPuzzle): StubServer {
  return stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true }) };
    if (call.path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    if (call.path === "/api/battlegrounds/puzzles") return { status: 200, body: { puzzle: answer } };
    return undefined;
  });
}

async function open(answer: BgPuzzle): Promise<void> {
  serve(answer);
  signIn();
  at(`${paths.battlegroundsPuzzles}?tier=easy`);
  render(<App />);
  await screen.findByTestId(bgTestid.puzzlePlay("easy"), undefined, SLOW);
}

function moves(): string {
  return screen.getByTestId(bgTestid.puzzlePlay("easy")).textContent ?? "";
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
  it("shows the server's goal and refuses a spent refresh in words, changing nothing", async () => {
    await open(puzzle());
    expect(screen.getByTestId(bgTestid.puzzleGoal)).toHaveTextContent("Win every fight.");
    expect(moves()).toMatch(/0 moves/);
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();

    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    expect(moves()).toMatch(/1 moves/);
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();

    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    expect(screen.getByTestId(bgTestid.refusal)).toHaveTextContent("This puzzle has no other shop to show.");
    expect(moves()).toMatch(/1 moves/);
  });

  it("Undo and Restart work before Submit and freeze after", async () => {
    await open(puzzle());
    const undo = (): HTMLElement => screen.getByTestId(bgTestid.puzzleUndo);
    const restart = (): HTMLElement => screen.getByTestId(bgTestid.puzzleRestart);
    expect(undo()).toBeDisabled();
    expect(restart()).toBeDisabled();

    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    expect(moves()).toMatch(/1 moves/);
    fireEvent.click(undo());
    expect(moves()).toMatch(/0 moves/);

    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    fireEvent.click(restart());
    expect(moves()).toMatch(/0 moves/);

    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    fireEvent.click(screen.getByTestId(bgTestid.puzzleSubmit));
    await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);
    expect(undo()).toBeDisabled();
    expect(restart()).toBeDisabled();
    expect(screen.getByTestId(bgTestid.puzzleAction("refresh"))).toBeDisabled();
  });

  it("Submit judges over the puzzle's seeds, and a fight it did not meet can be watched", async () => {
    const held = puzzle();
    await open(held);
    fireEvent.click(screen.getByTestId(bgTestid.puzzleSubmit));
    const shown = await screen.findByTestId(bgTestid.puzzleVerdict, undefined, SLOW);

    const judged = battlegrounds({ puzzleVerdict: { puzzle: held, log: [] } });
    if (judged.answer !== "puzzleVerdict") throw new Error("no verdict");
    const { verdict } = judged;
    expect(verdict.solved).toBe(false);
    expect(verdict.met).toBeGreaterThan(0);
    expect(verdict.met).toBeLessThan(verdict.fights);
    expect(verdict.missed).not.toBeUndefined();
    expect(within(shown).getByText(verdict.reason)).toBeTruthy();
    expect(shown).toHaveTextContent("Not solved.");

    fireEvent.click(screen.getByTestId(bgTestid.puzzleWatch));
    const replay = await screen.findByTestId(bgTestid.puzzleReplay, undefined, SLOW);
    const replayed = battlegrounds({ replayCombat: { input: verdict.watch, seat: "p1" } });
    if (replayed.answer !== "replay") throw new Error("no replay");
    expect(replay).toHaveTextContent(replayed.replay.result.winner);
    expect(replay).toHaveTextContent(replayed.replay.result.hash);
    expect(verdict.watch.seed).toBe(verdict.missed ?? "");
    // The missed fight plays again on the shared board, step by step.
    const steps = Number(replay.dataset["steps"]);
    expect(steps).toBeGreaterThan(0);
    expect(within(replay).getByRole("heading", { name: "The missed fight" })).toBeTruthy();
    expect(replay).toHaveTextContent("Step 1 of");
    if (steps > 1) {
      fireEvent.click(within(replay).getByTestId(bgTestid.puzzleWatchNext));
      const moved = screen.getByTestId(bgTestid.puzzleReplay);
      expect(moved.dataset["step"]).toBe("1");
      expect(moved).toHaveTextContent("Step 2 of");
      fireEvent.click(within(moved).getByTestId(bgTestid.puzzleWatchPrev));
      expect(screen.getByTestId(bgTestid.puzzleReplay).dataset["step"]).toBe("0");
    }
  });

  it("switching tiers starts over: no log, no verdict, no refusal", async () => {
    await open(puzzle());
    fireEvent.click(screen.getByTestId(bgTestid.puzzleAction("refresh")));
    expect(moves()).toMatch(/1 moves/);

    act(() => {
      navigate(`${paths.battlegroundsPuzzles}?tier=medium`);
    });
    await screen.findByTestId(bgTestid.puzzlePlay("medium"), undefined, SLOW);
    expect(screen.getByTestId(bgTestid.puzzlePlay("medium")).textContent ?? "").toMatch(/0 moves/);
    expect(screen.queryByTestId(bgTestid.puzzleVerdict)).toBeNull();
    expect(screen.queryByTestId(bgTestid.refusal)).toBeNull();
    expect(screen.getByTestId(bgTestid.puzzleUndo)).toBeDisabled();
  });

  it("signed out, it asks for an account and judges nothing", async () => {
    const server = serve(puzzle());
    at(`${paths.battlegroundsPuzzles}?tier=easy`);
    render(<App />);
    await waitFor(() => expect(window.location.pathname).toBe(paths.login), SLOW);
    expect(server.to("GET", "/api/battlegrounds/puzzles")).toEqual([]);
  });
});
