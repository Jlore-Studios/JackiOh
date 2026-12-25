// R8355000–R8355002 (#8355): a `puzzle` config on the practice worker's one machine: built from its position
// under its catalog version, no save, no kept game, no AI; undo and reset fold the position again; the report
// is the judge's verdict, here checked against the `puzzleJudge` binding on the same log.

import { describe, expect, it } from "vitest";

import { AI_GATE_BUDGET } from "@jackioh/ai";
import { carriedVersions, registeredCatalog } from "@jackioh/engine";
import type { Action, ActionBody } from "@jackioh/shared";

import { catalogAt, catalogVersion, puzzleJudge } from "../wasm/index.ts";
import type { Puzzle } from "../wire/generated/Puzzle.ts";
import { createPracticeDriver } from "./driver.ts";
import { memorySaveStore, type PracticeSaveStore } from "./saveStore.ts";
import type { PracticeRequest, PracticeRequestBody, PracticeResponse, PracticeSnapshot, PracticeStartConfig } from "./protocol.ts";

/** Core #8, Mr. Vanilla: a 1-cost 4/4 with no text. */
const VANILLA = "core-008";

/** The 4/4 at the enemy's 4-health hero wins; a turn passed does not. */
function lethal(version: string): Puzzle {
  return {
    id: "driver-lethal",
    catalogVersion: version,
    generatorVersion: 1,
    policyVersion: "v1",
    tier: "easy",
    goal: { kind: "lethal" },
    rating: 1000,
    position: { seed: "r8355000-driver", turn: 9, active: "p1", p1: { field: [VANILLA] }, p2: { health: 4 } },
  };
}

/** A free game's config, which the puzzle replaces: the seat it asks for is not the solver's. */
function config(puzzle: Puzzle): PracticeStartConfig {
  return { seed: "ignored", difficulty: "easy", humanSeat: "p2", deck: { kind: "random" }, puzzle };
}

type Driver = { send(body: PracticeRequestBody): PracticeResponse };

function driver(saves?: PracticeSaveStore): Driver {
  const core = createPracticeDriver({ now: () => 0, dev: true, budget: AI_GATE_BUDGET, ...(saves === undefined ? {} : { saves }) });
  let id = 0;
  return {
    send(body) {
      id += 1;
      return core.handle({ id, ...body } as PracticeRequest);
    },
  };
}

function snapshotOf(response: PracticeResponse): PracticeSnapshot {
  if (response.type === "started" || response.type === "snapshot") return response.snapshot;
  throw new Error(`expected a snapshot, got ${JSON.stringify(response).slice(0, 400)}`);
}

function attackHero(snapshot: PracticeSnapshot): ActionBody {
  const unit = snapshot.view.you.units.find((held) => held !== null);
  if (unit === undefined || unit === null) throw new Error("the solver has no unit");
  return { type: "attack", attackerId: unit.instanceId, targetId: "hero-p2" };
}

describe("R8355000 a puzzle on the practice machine", () => {
  it("R8355000 starts a puzzle with no save and its version's defs", () => {
    const saves = memorySaveStore();
    const free = driver(saves);
    snapshotOf(free.send({ type: "start", config: { seed: "driver-puzzle-free", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" } } }));
    const freeSave = saves.read();
    expect(freeSave).not.toBeNull();

    const version = carriedVersions().at(-1);
    if (version === undefined) throw new Error("the module carries no older version");
    const d = driver(saves);
    const started = d.send({ type: "start", config: config(lethal(version)) });
    if (started.type !== "started") throw new Error(`the puzzle did not start: ${JSON.stringify(started).slice(0, 400)}`);
    expect(started.aiSeat, "the solver is the position's active player").toBe("p2");
    expect(started.snapshot.view.viewer).toBe("p1");
    expect(started.snapshot.aiToAct).toBe(false);
    expect(started.defs).toEqual(catalogAt(version));
    expect(started.defs).not.toBe(registeredCatalog());

    const over = snapshotOf(d.send({ type: "act", action: attackHero(started.snapshot) }));
    expect(over.view.result).not.toBeNull();
    expect(over.lethal ?? false, "no lethal hint").toBe(false);
    expect(saves.read(), "the free game's save is untouched").toEqual(freeSave);
    expect(saves.readReplays(), "a puzzle is never kept").toEqual([]);
    expect(d.send({ type: "aiStep" }).type, "a puzzle has no AI seat").toBe("failed");
    expect(d.send({ type: "debug" }).type, "nothing dealt to fold").toBe("failed");
    expect(d.send({ type: "start", config: config(lethal("v-gone")) }).type).toBe("failed");
  });
});

describe("R8355001 undo and reset", () => {
  it("R8355001 undo and reset answer the earlier snapshots", () => {
    const d = driver();
    const opening = snapshotOf(d.send({ type: "start", config: config(lethal(catalogVersion())) }));
    expect(d.send({ type: "undo" }), "nothing to undo").toEqual(expect.objectContaining({ type: "failed" }));
    expect(opening.canRewind, "at the opening").toBeUndefined();

    const turnPassed = snapshotOf(d.send({ type: "act", action: { type: "endTurn" } }));
    expect(turnPassed.view.result, "Submit ends the puzzle").not.toBeNull();
    expect(turnPassed.canRewind, "after a Submit").toBe(true);
    const undone = snapshotOf(d.send({ type: "undo" }));
    expect(undone.view.result, "undo reopens it").toBeNull();
    expect(undone.view).toEqual(opening.view);
    expect(undone.canRewind, "after undoing the only action").toBeUndefined();

    const won = snapshotOf(d.send({ type: "act", action: attackHero(undone) }));
    expect(won.view.result).not.toBeNull();
    const reset = snapshotOf(d.send({ type: "reset" }));
    expect(reset.view).toEqual(opening.view);
    expect(reset.legal).toEqual(opening.legal);
    expect(reset.canRewind, "after a reset").toBeUndefined();
  });
});

describe("R8355002 the report", () => {
  it("R8355002 the report equals puzzleJudge on the log", () => {
    const puzzle = lethal(catalogVersion());
    const d = driver();
    const opening = snapshotOf(d.send({ type: "start", config: config(puzzle) }));
    expect(d.send({ type: "puzzleReport" }), "refused before the end").toEqual(expect.objectContaining({ type: "failed" }));

    const body = attackHero(opening);
    snapshotOf(d.send({ type: "act", action: body }));
    const answered = d.send({ type: "puzzleReport" });
    if (answered.type !== "puzzleReport") throw new Error(`expected a report, got ${JSON.stringify(answered).slice(0, 400)}`);
    const log: Action[] = [{ ...body, playerId: "p1", nonce: "h0" }];
    expect(answered.log).toEqual(log);
    expect(answered.verdict).toEqual(puzzleJudge(puzzle, log));
    expect(answered.verdict.solved).toBe(true);
  });
});
