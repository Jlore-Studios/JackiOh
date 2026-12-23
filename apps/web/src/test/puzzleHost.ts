// A scripted practice worker for a puzzle's screens (#8360): a log that grows by each act, shrinks by Undo and
// empties by Reset, an end on Submit, and a verdict the test names. No rule is played.

import { vi, type Mock } from "vitest";

import type { Action, ActionBody, PlayerView } from "@jackioh/shared";

import { currentCatalog } from "../game/currentCatalog.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot } from "../practice/protocol.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import { baseView, emptySide, unit } from "./fixtures.ts";

/** The solver's one Unit, and its attack on the enemy hero. */
export const SOLVER_UNIT = "solver-unit";
export const ATTACK: ActionBody = { type: "attack", attackerId: SOLVER_UNIT, targetId: "hero-p2" };

export function puzzleOf(id: string, goal: PuzzleGoal = { kind: "lethal" }, over: Partial<Puzzle> = {}): Puzzle {
  return {
    id,
    catalogVersion: "test",
    generatorVersion: 1,
    policyVersion: "v1",
    tier: "easy",
    goal,
    rating: 812.4,
    position: { seed: id, turn: 9, active: "p1", p1: { field: ["core-004"] }, p2: { health: 3 } },
    ...over,
  };
}

export type PuzzleHostScript = {
  factory: Mock<() => PracticeHost>;
  requests: PracticeRequestBody[];
  /** The puzzles started. */
  started(): string[];
  acted(): ActionBody[];
  count(type: PracticeRequestBody["type"]): number;
};

export type PuzzleHostOptions = {
  /** Each report's `solved`, in order; the last goes on. */
  solved?: readonly boolean[];
  /** The starts that fail first. */
  startFails?: number;
  /** An attack ends the game, won, as a Lethal does. */
  attackWins?: boolean;
};

export function puzzleHost({ solved = [true], startFails = 0, attackWins = false }: PuzzleHostOptions = {}): PuzzleHostScript {
  const requests: PracticeRequestBody[] = [];
  const verdicts = [...solved];
  let failures = startFails;
  let id = 0;
  let log: Action[] = [];

  const resultNow = (): PlayerView["result"] => {
    const last = log[log.length - 1];
    if (last?.type === "endTurn") return { winner: "draw", reason: "puzzle-submitted" };
    return last?.type === "attack" && attackWins ? { winner: "p1", reason: "hero-death" } : null;
  };
  const snapshot = (): PracticeSnapshot => {
    const result = resultNow();
    const moved = log.some((action) => action.type === "attack");
    return {
      view: baseView({
        viewer: "p1",
        turn: 9,
        active: "p1",
        phase: "main",
        // The engine pins it off for a puzzle (R8352001).
        autoEndTurn: false,
        you: emptySide("p1", { units: [unit("p1", { instanceId: SOLVER_UNIT, canAct: !moved }), null, null, null, null] }),
        opponent: emptySide("p2", { hand: { count: 0 } }),
        result,
      }),
      legal: result !== null ? [] : [...(moved ? [] : [ATTACK]), { type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }],
      aiToAct: false,
      error: null,
      moves: log.length,
    };
  };

  const answer = (body: PracticeRequestBody): PracticeResponse => {
    id += 1;
    switch (body.type) {
      case "start":
        if (failures > 0) {
          failures -= 1;
          return { id, type: "failed", message: "the puzzle's position is refused" };
        }
        log = [];
        return { id, type: "started", snapshot: snapshot(), defs: currentCatalog().cards, aiSeat: "p2" };
      case "act":
        log = [...log, { ...body.action, playerId: "p1", nonce: `h${String(log.length)}` }];
        return { id, type: "snapshot", snapshot: snapshot() };
      case "undo":
        log = log.slice(0, -1);
        return { id, type: "snapshot", snapshot: snapshot() };
      case "reset":
        log = [];
        return { id, type: "snapshot", snapshot: snapshot() };
      case "puzzleReport": {
        const next = verdicts.length > 1 ? verdicts.shift() : verdicts[0];
        return { id, type: "puzzleReport", verdict: { solved: next === true, reason: "scripted" }, log };
      }
      default:
        return { id, type: "failed", message: `a scripted puzzle has no ${body.type}` };
    }
  };

  return {
    factory: vi.fn(() => ({
      request(body: PracticeRequestBody) {
        requests.push(body);
        return Promise.resolve(answer(body));
      },
      dispose() {},
    })),
    requests,
    started: () => requests.flatMap((body) => (body.type === "start" ? [body.config.puzzle?.id ?? ""] : [])),
    acted: () => requests.flatMap((body) => (body.type === "act" ? [body.action] : [])),
    count: (type) => requests.filter((body) => body.type === type).length,
  };
}
