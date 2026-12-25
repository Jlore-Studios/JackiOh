// A scripted practice host for a puzzle (#8360): `endTurn` ends the game as submitted, `verdicts` answers each report in
// turn (solved once they run out), and a rewind reopens it; `solvedBoard` deals a board that Submit solves (R9269002). `hold` keeps one request type unanswered until released, and
// `failNext` answers its next request with a failure. It plays no rules (rule 7).

import { vi, type Mock } from "vitest";

import type { Action, ActionBody } from "@jackioh/shared";

import type { PracticeHost } from "../../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot } from "../../practice/protocol.ts";
import { baseView, emptySide } from "../../test/fixtures.ts";
import type { Puzzle } from "../../wire/generated/Puzzle.ts";

export function puzzleFixture(id: string, overrides: Partial<Puzzle> = {}): Puzzle {
  return {
    id,
    catalogVersion: "v1",
    generatorVersion: 1,
    policyVersion: "v1",
    tier: "easy",
    goal: { kind: "lethal" },
    position: { seed: id, turn: 9, active: "p1", p1: {}, p2: {} } as Puzzle["position"],
    rating: 800,
    ...overrides,
  };
}

function snapshot(over: boolean, solvedBoard = false): PracticeSnapshot {
  return {
    view: baseView({
      viewer: "p1",
      turn: 9,
      active: "p1",
      phase: "main",
      you: emptySide("p1"),
      opponent: emptySide("p2"),
      result: over ? { winner: "draw", reason: "puzzle-submitted" } : null,
    }),
    legal: over ? [] : [{ type: "endTurn" }, { type: "concede" }],
    aiToAct: false,
    error: null,
    ...(solvedBoard ? { submits: true as const } : {}),
  };
}

export type PuzzleHost = {
  factory: Mock<() => PracticeHost>;
  requests: PracticeRequestBody[];
  /** The ids of the puzzles started. */
  started: () => string[];
  acts: () => ActionBody[];
  count: (type: PracticeRequestBody["type"]) => number;
  /** Keeps every later request of `type` unanswered until the returned release is called. */
  hold: (type: PracticeRequestBody["type"]) => () => void;
  failNext: (type: PracticeRequestBody["type"], message: string) => void;
};

export const SUBMITTED_LOG: Action[] = [{ type: "endTurn", playerId: "p1", nonce: "h0" }];

export function puzzleHost(verdicts: boolean[] = [], startFails = 0, solvedBoard = false): PuzzleHost {
  const requests: PracticeRequestBody[] = [];
  let failures = startFails;
  let over = false;
  let id = 0;
  const gates = new Map<PracticeRequestBody["type"], Promise<void>>();
  const failing = new Map<PracticeRequestBody["type"], string>();
  const answer = (body: PracticeRequestBody): PracticeResponse => {
    id += 1;
    const message = failing.get(body.type);
    if (message !== undefined) {
      failing.delete(body.type);
      return { id, type: "failed", message };
    }
    switch (body.type) {
      case "start":
        if (failures > 0) {
          failures -= 1;
          return { id, type: "failed", message: "the puzzle could not be built" };
        }
        over = false;
        return { id, type: "started", snapshot: snapshot(false, solvedBoard), defs: {}, aiSeat: "p2" };
      case "act":
        over = body.action.type === "endTurn" || body.action.type === "concede";
        return { id, type: "snapshot", snapshot: snapshot(over) };
      case "undo":
      case "reset":
        over = false;
        return { id, type: "snapshot", snapshot: snapshot(false) };
      case "puzzleReport": {
        const solved = verdicts.shift() ?? true;
        return { id, type: "puzzleReport", verdict: { solved, reason: "judged", finalHash: "h" }, log: SUBMITTED_LOG };
      }
      default:
        return { id, type: "failed", message: `a puzzle asks no ${body.type}` };
    }
  };
  const factory = vi.fn((): PracticeHost => ({
    request(body) {
      requests.push(body);
      const response = answer(body);
      const gate = gates.get(body.type);
      return gate === undefined ? Promise.resolve(response) : gate.then(() => response);
    },
    dispose() {},
  }));
  return {
    factory,
    requests,
    started: () => requests.flatMap((body) => (body.type === "start" && body.config.puzzle !== undefined ? [body.config.puzzle.id] : [])),
    acts: () => requests.flatMap((body) => (body.type === "act" ? [body.action] : [])),
    count: (type) => requests.filter((body) => body.type === type).length,
    hold: (type) => {
      let release: () => void = () => undefined;
      gates.set(
        type,
        new Promise<void>((resolve) => {
          release = resolve;
        }),
      );
      return () => {
        gates.delete(type);
        release();
      };
    },
    failNext: (type, message) => {
      failing.set(type, message);
    },
  };
}
