// SPEC §15.14: Play together's Runs tab lists the friends' kept runs as the server answers them, and a run
// opened folds its file in this browser and shows what the fold says (R6063305); "Play this seed" opens the
// start screen with the run's seed typed in (R6063306). The run's rules are the dungeon fixtures' scripted
// bindings (`dungeon/test/fixtures.ts`): a Go enters a fight, a lost fight ends the run.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { RunAction, RunFile } from "@jackioh/run";

import { linkedSeed, playSeedPath } from "../dungeon/seed.ts";
import { resetBindings, setupOf, wasmBindings } from "../dungeon/test/fixtures.ts";
import type { FriendRun, FriendRunFile } from "../net/runs.ts";
import { RunsTab } from "./RunsTab.tsx";
import { runsTestid } from "./testids.ts";

const server = vi.hoisted(() => ({
  runs: [] as FriendRun[],
  files: new Map<string, FriendRunFile | null>(),
}));
const navigated = vi.hoisted(() => ({ paths: [] as string[] }));

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../dungeon/test/fixtures.ts")).wasmBindings,
}));

vi.mock("../net/runs.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  getFriendsRuns: vi.fn(() => Promise.resolve(server.runs)),
  getFriendRun: vi.fn((profileId: string, runId: string) => Promise.resolve(server.files.get(`${profileId}/${runId}`) ?? null)),
}));

vi.mock("../net/navigate.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  navigate: vi.fn((path: string) => {
    navigated.paths.push(path);
    return true;
  }),
}));

const WON = { type: "fightOver", won: true, hp: 25, damageDealt: 9, healingDone: 0, cardsDrawn: 4, turns: 5 } as const;
const LOST = { ...WON, won: false, hp: 0 } as const;

function listed(over: Partial<FriendRun> & Pick<FriendRun, "runId">): FriendRun {
  return {
    owner: { profileId: "p-bea", username: "Bea#1" },
    seed: "ABCDEF",
    daily: false,
    catalog: "test-catalog",
    startedAt: "2026-12-08T10:00:00.000Z",
    updatedAt: "2026-12-08T10:30:00.000Z",
    finished: false,
    summary: { rowReached: 2, hp: 30, maxHp: 50, score: 240, cursePoints: 0, phase: "fight", enemy: "Rogue Model" },
    fights: 0,
    ...over,
  };
}

function file(log: RunAction[]): RunFile {
  return { setup: setupOf(), unlocks: { level: 1, cards: [], artifacts: [], owned: null }, log };
}

beforeEach(() => {
  server.runs = [];
  server.files.clear();
  navigated.paths = [];
  resetBindings();
});

afterEach(() => {
  cleanup();
});

describe("the Runs tab", () => {
  it("R6063305 lists the friends' runs in the server's order, each saying where it stands", async () => {
    server.runs = [
      listed({ runId: "current" }),
      listed({
        runId: "done",
        owner: { profileId: "p-cy", username: "Cy#2" },
        finished: true,
        summary: { rowReached: 7, hp: 0, maxHp: 50, score: 900, cursePoints: 0, phase: "dead", enemy: null },
      }),
    ];
    render(<RunsTab />);
    const rows = await screen.findAllByTestId(runsTestid.row);
    expect(rows.map((row) => row.getAttribute("data-run-id"))).toEqual(["current", "done"]);
    expect(rows[0]?.textContent).toContain("In progress · Row 2 · 30/50 HP · Facing Rogue Model · Score: 240");
    expect(rows[1]?.textContent).toContain("Lost · Row 7 · Score: 900");
  });

  it("R6063305 says so when no friend has a run", async () => {
    render(<RunsTab />);
    expect(await screen.findByTestId(runsTestid.none)).toBeInTheDocument();
  });

  it("R6063305 a run opened folds its file here and shows the fights, the score and the map", async () => {
    server.runs = [listed({ runId: "current", fights: 0 })];
    server.files.set(
      "p-bea/current",
      { ...listed({ runId: "current" }), file: file([{ type: "go", col: 1 }, WON, { type: "go", col: 0 }, LOST]) },
    );
    render(<RunsTab />);
    fireEvent.click(await screen.findByTestId(runsTestid.open));
    const view = await screen.findByTestId(runsTestid.view);
    expect(wasmBindings.runFold).toHaveBeenCalled();
    const fights = within(view).getAllByTestId(runsTestid.fight);
    expect(fights.map((fight) => fight.getAttribute("data-won"))).toEqual(["true", "false"]);
    expect(fights.map((fight) => fight.textContent)).toEqual(["Fight 1: won", "Fight 2: lost"]);
    // The fold's own numbers, not the list's: the stand-in scores 120 and stood on row 1 (shown as 2).
    expect(within(view).getByTestId(runsTestid.score).textContent).toBe("Score: 120 · Row reached: 2");
    // The fold says the run is over (a lost fight ends it), whatever the upload said.
    expect(view.textContent).toContain("Lost");

    fireEvent.click(within(view).getByTestId(runsTestid.back));
    expect(await screen.findByTestId(runsTestid.row)).toBeInTheDocument();
  });

  it("R6063305 a file this build cannot fold shows as unavailable, never as a guess", async () => {
    server.runs = [listed({ runId: "old", catalog: "v0.0.1" })];
    server.files.set("p-bea/old", { ...listed({ runId: "old", catalog: "v0.0.1" }), file: file([]) });
    render(<RunsTab />);
    fireEvent.click(await screen.findByTestId(runsTestid.open));
    expect(await screen.findByTestId(runsTestid.unavailable)).toBeInTheDocument();
    expect(screen.queryByTestId(runsTestid.score)).toBeNull();
  });

  it("R6063305 a run no longer kept says so and stays on the list", async () => {
    server.runs = [listed({ runId: "gone" })];
    render(<RunsTab />);
    fireEvent.click(await screen.findByTestId(runsTestid.open));
    await waitFor(() => {
      expect(screen.getByRole("alert").textContent).toBe("This run is no longer shared.");
    });
    expect(screen.getByTestId(runsTestid.row)).toBeInTheDocument();
  });

  it("R6063306 Play this seed opens the start screen with the run's seed typed in", async () => {
    server.runs = [listed({ runId: "current", seed: "QWERTY" })];
    server.files.set("p-bea/current", { ...listed({ runId: "current", seed: "QWERTY" }), file: file([]) });
    render(<RunsTab />);
    fireEvent.click(await screen.findByTestId(runsTestid.open));
    fireEvent.click(await screen.findByTestId(runsTestid.playSeed));
    expect(navigated.paths).toEqual([playSeedPath("QWERTY")]);
    expect(playSeedPath("QWERTY")).toBe("/dungeon?seed=QWERTY");
    expect(linkedSeed("?seed=QWERTY")).toBe("QWERTY");
    expect(linkedSeed("?seed=qwerty")).toBeNull();
    expect(linkedSeed("?seed=QWE")).toBeNull();
    expect(linkedSeed("")).toBeNull();
  });
});
