// SPEC §15.14: a signed-in player's dungeon runs go to the server for their friends (R6063304), only while
// the tab's social socket is live, never past the server's cap (R6063301) and never while "Friends can see my
// dungeon runs" is off (R6063303). The run's rules are the fixtures' scripted bindings, as in `store.test.ts`.

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { RunFile } from "@jackioh/run";

import type { RunShareUpload } from "../net/runs.ts";
import { RUN_SHARE_FILE_BYTES_MAX } from "../wire/serverConfig.ts";
import { resetRunShareForTests, runShareId, shareRun } from "./share.ts";
import { DEFAULT_RUN_SHARING, parseRunSharing, readRunSharing, resetRunSharingForTests, writeRunSharing } from "./sharing.ts";
import { __resetDungeonForTests, useDungeon } from "./store.ts";
import { resetBindings, setupOf } from "./test/fixtures.ts";

const socket = vi.hoisted(() => ({ live: false, listeners: new Set<() => void>() }));
const session = vi.hoisted(() => ({ token: "token-1" as string | null }));
const sent = vi.hoisted(() => ({ calls: [] as { runId: string; run: RunShareUpload }[] }));

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).wasmBindings,
  runMaxHp: vi.fn(() => 50),
  runFightSetup: vi.fn(() => ({ enemy: { name: "Rogue Model" } })),
}));

vi.mock("../practice/saveStore.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  clearStoredRunFight: vi.fn(),
}));

vi.mock("../together/socialPoll.ts", () => ({
  socialLive: () => socket.live,
  onSocialLive: (listener: () => void) => {
    socket.listeners.add(listener);
    return () => {
      socket.listeners.delete(listener);
    };
  },
}));

vi.mock("../net/session.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  readSession: () => (session.token === null ? null : { accessToken: session.token }),
}));

vi.mock("../net/gate.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  withSession: <T,>(call: (token: string) => Promise<T>) => call(session.token ?? "none"),
}));

vi.mock("../net/runs.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  putRun: vi.fn((_token: string, runId: string, run: RunShareUpload) => {
    sent.calls.push({ runId, run });
    return Promise.resolve(null);
  }),
}));

/** The socket turns live, as `socialPoll.ts` tells its listeners. */
function goLive(): void {
  socket.live = true;
  for (const listener of [...socket.listeners]) listener();
}

/** Every send's promise settles, so the next one in line goes. */
async function settle(): Promise<void> {
  for (let i = 0; i < 5; i++) await Promise.resolve();
}

function upload(over: Partial<RunShareUpload> = {}): RunShareUpload {
  const file: RunFile = { setup: setupOf(), unlocks: { level: 1, cards: [], artifacts: [], owned: null }, log: [] };
  return {
    seed: "ABCDEF",
    daily: false,
    catalog: "test-catalog",
    startedAt: 1_000,
    finished: false,
    summary: { rowReached: 0, hp: 30, maxHp: 50, score: 0, cursePoints: 0, phase: "map", enemy: null },
    file,
    ...over,
  };
}

beforeEach(() => {
  socket.live = false;
  socket.listeners.clear();
  session.token = "token-1";
  sent.calls = [];
  localStorage.clear();
  resetRunShareForTests();
  resetRunSharingForTests();
  resetBindings();
  __resetDungeonForTests();
});

afterEach(() => {
  cleanup();
});

describe("a dungeon run's upload", () => {
  it("R6063304 waits for the social socket, then sends each run's newest upload once", async () => {
    shareRun("run-a", upload({ summary: { ...upload().summary, rowReached: 1 } }));
    shareRun("run-a", upload({ summary: { ...upload().summary, rowReached: 2 } }));
    shareRun("run-b", upload({ seed: "GHIJKL" }));
    await settle();
    expect(sent.calls).toEqual([]);

    goLive();
    await settle();
    expect(sent.calls.map((call) => [call.runId, call.run.summary.rowReached])).toEqual([
      ["run-a", 2],
      ["run-b", 0],
    ]);

    // Live now: the next goes at once.
    shareRun("run-a", upload({ finished: true }));
    await settle();
    expect(sent.calls).toHaveLength(3);
    expect(sent.calls[2]?.run.finished).toBe(true);
  });

  it("R6063304 sends nothing for a signed-out player, and a run's id is its seed and start", async () => {
    session.token = null;
    socket.live = true;
    shareRun("run-a", upload());
    await settle();
    expect(sent.calls).toEqual([]);
    expect(runShareId("ABCDEF", 1_700_000_000_000)).toMatch(/^abcdef-[0-9a-z]+$/u);
    expect(runShareId("ABCDEF", 1_700_000_000_000)).toBe(runShareId("ABCDEF", 1_700_000_000_000));
  });

  it("R6063301 keeps a run past the server's cap on the device", async () => {
    socket.live = true;
    const huge = "x".repeat(RUN_SHARE_FILE_BYTES_MAX);
    const big = upload();
    shareRun("run-a", { ...big, file: { ...big.file, setup: { ...big.file.setup, starter: [huge] } } });
    await settle();
    expect(sent.calls).toEqual([]);
    shareRun("run-a", upload());
    await settle();
    expect(sent.calls).toHaveLength(1);
  });

  it("R6063303 sends nothing while sharing is off, which is on by default and only false turns off", async () => {
    expect(readRunSharing()).toEqual(DEFAULT_RUN_SHARING);
    expect(parseRunSharing({})).toEqual({ shareWithFriends: true });
    expect(parseRunSharing({ shareWithFriends: "no" })).toEqual({ shareWithFriends: true });
    expect(parseRunSharing({ shareWithFriends: false })).toEqual({ shareWithFriends: false });

    shareRun("run-a", upload());
    writeRunSharing({ shareWithFriends: false });
    goLive();
    shareRun("run-b", upload());
    await settle();
    expect(sent.calls, "a run waiting when sharing went off goes nowhere").toEqual([]);

    writeRunSharing({ shareWithFriends: true });
    shareRun("run-c", upload());
    await settle();
    expect(sent.calls.map((call) => call.runId)).toEqual(["run-c"]);
  });

  it("R6063304 the store sends a run at its start, after each fight and when it ends", async () => {
    socket.live = true;
    const { result } = renderHook(() => useDungeon());
    act(() => {
      expect(result.current.start(setupOf())).toBeNull();
    });
    await settle();
    expect(sent.calls).toHaveLength(1);
    const first = sent.calls[0];
    expect(first?.runId).toMatch(/^abcdef-[0-9a-z]+$/u);
    expect(first?.run.finished).toBe(false);
    expect(first?.run.file.log).toEqual([]);

    // A step onto the map sends nothing; the fight's end does.
    act(() => {
      expect(result.current.act({ type: "go", col: 0 })).toBeNull();
    });
    await settle();
    expect(sent.calls).toHaveLength(1);
    const won = { type: "fightOver", won: true, hp: 25, damageDealt: 9, healingDone: 0, cardsDrawn: 4, turns: 5 } as const;
    act(() => {
      expect(result.current.act(won)).toBeNull();
    });
    await settle();
    expect(sent.calls).toHaveLength(2);
    expect(sent.calls[1]?.runId).toBe(first?.runId);
    expect(sent.calls[1]?.run.file.log).toHaveLength(2);
    expect(sent.calls[1]?.run.summary).toMatchObject({ rowReached: 1, maxHp: 50, phase: "map", enemy: null });

    act(() => {
      result.current.abandon();
    });
    await settle();
    expect(sent.calls).toHaveLength(3);
    expect(sent.calls[2]?.run.finished).toBe(true);
    expect(sent.calls[2]?.run.summary.phase).toBe("dead");
  });
});
