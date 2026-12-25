// A scripted practice host for a puzzle (#8360): `endTurn` ends the game as submitted, `verdicts` answers each report in
// turn (solved once they run out), and a rewind reopens it. It counts the accepted actions, so a snapshot says when one can
// be taken back (R8355001). `hold` keeps one request type unanswered until released, `failNext` answers its next request
// with a failure and `refuseNext` refuses the next action. `armed` gives the solver a unit that may attack, a move that
// ends no puzzle, and `solvedBoard` deals a board that Submit solves (R9269002). It plays no rules (rule 7).

import { vi, type Mock } from "vitest";

import type { Action, ActionBody } from "@jackioh/shared";

import type { PracticeHost } from "../../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot } from "../../practice/protocol.ts";
import { baseView, emptySide, unit } from "../../test/fixtures.ts";
import { catalogVersion } from "../../wasm/index.ts";
import type { Puzzle } from "../../wire/generated/Puzzle.ts";

export function puzzleFixture(id: string, overrides: Partial<Puzzle> = {}): Puzzle {
  return {
    id,
    // R9308000: a board starts only a version the build carries.
    catalogVersion: catalogVersion(),
    generatorVersion: 1,
    policyVersion: "v1",
    tier: "easy",
    goal: { kind: "lethal" },
    position: { seed: id, turn: 9, active: "p1", p1: {}, p2: {} } as Puzzle["position"],
    rating: 800,
    ...overrides,
  };
}

const ATTACK: ActionBody = { type: "attack", attackerId: "u1", targetId: "hero-p2" };

type Table = { over: boolean; armed: boolean; accepted: number; error: string | null };

function snapshot({ over, armed, accepted, error }: Table): PracticeSnapshot {
  const you = armed ? emptySide("p1", { units: [unit("p1", { instanceId: "u1" }), null, null, null, null] }) : emptySide("p1");
  return {
    view: baseView({
      viewer: "p1",
      turn: 9,
      active: "p1",
      phase: "main",
      // R8352001: a puzzle turns automatic turn end off, so the board sends no action of its own.
      autoEndTurn: false,
      you,
      opponent: emptySide("p2"),
      result: over ? { winner: "draw", reason: "puzzle-submitted" } : null,
    }),
    legal: over ? [] : [{ type: "endTurn" }, { type: "concede" }, ...(armed ? [ATTACK] : [])],
    aiToAct: false,
    error,
    ...(accepted > 0 ? { canRewind: true as const } : {}),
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
  /** The next action answers with the board as it was and `message` as its error. */
  refuseNext: (message: string) => void;
};

export const SUBMITTED_LOG: Action[] = [{ type: "endTurn", playerId: "p1", nonce: "h0" }];

export function puzzleHost(verdicts: boolean[] = [], startFails = 0, armed = false, solvedBoard = false): PuzzleHost {
  const requests: PracticeRequestBody[] = [];
  let failures = startFails;
  let over = false;
  let accepted = 0;
  let refusing: string | null = null;
  let id = 0;
  const table = (error: string | null = null): PracticeSnapshot => snapshot({ over, armed, accepted, error });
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
        accepted = 0;
        return { id, type: "started", snapshot: { ...table(), ...(solvedBoard ? { submits: true as const } : {}) }, defs: {}, aiSeat: "p2" };
      case "act": {
        const error = refusing;
        refusing = null;
        if (error === null) {
          accepted += 1;
          over = body.action.type === "endTurn" || body.action.type === "concede";
        }
        return { id, type: "snapshot", snapshot: table(error) };
      }
      case "undo":
      case "reset":
        over = false;
        accepted = body.type === "undo" ? Math.max(0, accepted - 1) : 0;
        return { id, type: "snapshot", snapshot: table() };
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
    refuseNext: (message) => {
      refusing = message;
    },
  };
}
