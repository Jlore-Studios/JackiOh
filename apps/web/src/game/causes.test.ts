// Reading a batch's causes (causes.ts): R8519000's alignment and beats, R8519002's counter and merged runs,
// R8519004's hidden sources. The runner's half is animations.causes.test.ts.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { baseView, withEvents } from "../test/fixtures.ts";
import { legibilityBatch, playBatch } from "../test/legibilityClip.ts";
import { CAUSE_BEAT_MS, CAUSE_FLOOR_MS, CAUSE_SCALE_MIN, castTotals, causeBeat, causePlan, causeScale, freshCauses, mergeRunAt, type CausePlan, type EventCause } from "./causes.ts";

const hit = (targetId: string, amount = 2): GameEvent => ({ type: "damage", sourceId: "s", targetId, amount, combat: false });
const played = (instanceId: string): GameEvent => ({ type: "cardPlayed", player: "p2", instanceId, defId: instanceId === "hidden" ? "hidden" : "core-010", costPaid: 0 });
const prompt = { type: "promptOpened", player: "p2" } as unknown as GameEvent;
const answer = { type: "promptAnswered", player: "p2" } as unknown as GameEvent;

describe("R8519002 the counter", () => {
  const casts = [1, 2, 3].map((ordinal) => ({ by: "box", ordinal }));

  it("R8519002 the counter gives no total while a prompt is open", () => {
    expect(castTotals(casts, [played("a"), prompt])).toEqual([null, null, null]);
    expect(castTotals(casts, [played("a"), prompt, answer])).toEqual([3, 3, 3]);
    expect(castTotals(casts, [played("a")])).toEqual([3, 3, 3]);
  });

  it("R8519002 each caster, and a caster played again, has a total of its own", () => {
    const mixed = [{ by: "box", ordinal: 1 }, { by: "inner", ordinal: 1 }, { by: "box", ordinal: 2 }, { by: "box", ordinal: 1 }];
    expect(castTotals(mixed, [])).toEqual([2, 1, 2, 1]);
  });
});

describe("R8519000 reading a view's causes", () => {
  it("R8519000 a parent before the fresh events is dropped", () => {
    const events = [played("old"), hit("x"), hit("y")];
    const view = { ...withEvents(baseView(), events), causes: [{}, { sourceId: "old", parent: 0 }, { sourceId: "x", parent: 1 }] } as unknown as PlayerView;
    const fresh = freshCauses(view, events.slice(1)) ?? [];
    expect(fresh).toHaveLength(2);
    expect(fresh[0]?.sourceId).toBe("old");
    expect(fresh[0]?.parent, "its parent came before the batch").toBeUndefined();
    expect(fresh[1]?.parent).toBe(0);
  });

  it("R8519005 a Death that destroys is a cause of its own, nested, and its card's killer is not blamed", () => {
    const died = (instanceId: string): GameEvent => ({ type: "destroyed", instanceId }) as unknown as GameEvent;
    // A row of Dominoes (PB #6), the first dying to the wall it attacked.
    const events: GameEvent[] = [
      { type: "attackDeclared", attackerId: "d1", targetId: "wall", forced: false },
      { type: "damage", sourceId: "wall", targetId: "d1", amount: 3, combat: true },
      died("d1"),
      died("d2"),
      died("d3"),
    ];
    const plan = causePlan(events, [
      {},
      { parent: 0, depth: 1 },
      { parent: 1, depth: 2 },
      { sourceId: "d1", parent: 2, depth: 3 },
      { sourceId: "d2", parent: 3, depth: 4 },
    ]);
    expect(plan?.nodes.slice(2).map((node) => node?.actor)).toEqual(["wall", "d1", "d2"]);
    const levels = plan?.nodes.slice(2).map((node) => node?.level ?? -1) ?? [];
    expect(levels, "each Domino within the one before").toEqual([...new Set(levels)].sort((a, b) => a - b));
    expect(new Set(plan?.nodes.slice(2).map((node) => node?.key)).size).toBe(3);
  });

  it("R8519000 a view with no causes gives none", () => {
    const events = [hit("x")];
    const { causes: _none, ...view } = withEvents(baseView(), events);
    expect(causePlan(events, freshCauses(view as PlayerView, events))).toBeNull();
  });

  it("R8519000 the speed and a long chain shorten a beat, never below the floor", () => {
    expect(causeBeat(0, 1, false).ms).toBe(CAUSE_BEAT_MS);
    expect(causeBeat(0, 0.25, false).ms).toBe(CAUSE_BEAT_MS * 4);
    expect(causeBeat(0, 3, false).ms).toBe(CAUSE_FLOOR_MS);
    expect(causeBeat(6, 1, true).ms).toBeLessThan(CAUSE_BEAT_MS);
    expect(causeBeat(99, 1, true).ms).toBe(CAUSE_FLOOR_MS);
    expect(causeBeat(99, 1, false).ms).toBe(CAUSE_BEAT_MS);
  });
});

describe("R8519002 merged runs", () => {
  const all: EventCause[] = Array.from({ length: 12 }, () => ({ sourceId: "s" }));
  const planOf = (events: readonly GameEvent[]): CausePlan => {
    const plan = causePlan(events, all.slice(0, events.length));
    if (plan === null) throw new Error("no plan");
    return plan;
  };

  it("R8519002 a merged run is one amount on targets of their own, in a long chain only", () => {
    const events = Array.from({ length: 9 }, (_, i) => hit(`t${String(i)}`));
    expect(mergeRunAt(events, 0, planOf(events))).toEqual({ merged: { count: 9, amount: 2, tone: "damage" }, length: 9 });
    expect(mergeRunAt(events, 0, { ...planOf(events), long: false })).toBeNull();
    const twice = [...events.slice(0, 4), hit("t0"), ...events.slice(4)];
    expect(mergeRunAt(twice, 0, planOf(twice))?.length, "a target hit again starts a new run").toBe(4);
    const other = [...events.slice(0, 3), hit("u", 5), ...events.slice(3)];
    expect(mergeRunAt(other, 0, planOf(other))?.length, "another amount ends the run").toBe(3);
    const pair = [hit("a"), hit("b"), hit("a"), ...events];
    expect(mergeRunAt(pair, 0, planOf(pair)), "two are not worth a count").toBeNull();
  });

  it("R8519002 nesting shrinks a cause a step a level, down to a size that still reads", () => {
    expect(causeScale(0)).toBe(1);
    expect(causeScale(1)).toBeLessThan(1);
    expect(causeScale(99)).toBe(CAUSE_SCALE_MIN);
  });
});

describe("R8519004 a source the viewer may not read", () => {
  it("R8519004 an event with no cause after a hidden cast gets no source", () => {
    const batch = legibilityBatch("joggs-box");
    const { entries } = playBatch(batch);
    const at = entries.findIndex((entry) => entry.cast !== undefined && entry.cause?.instanceId === null);
    expect(at).toBeGreaterThan(-1);
    const hidden = entries[at]?.cause;
    expect(hidden).toMatchObject({ defId: null, instanceId: null, at: null, links: [] });
    const next = entries.slice(at + 1).findIndex((entry) => entry.cast !== undefined || entry.beat !== undefined);
    const after = entries.slice(at + 1, at + 1 + next);
    expect(after.length, "what the hidden card did still plays").toBeGreaterThan(0);
    for (const entry of after) expect(entry.cause, entry.type).toBeUndefined();
  });

  it("R8519004 what follows from a hidden card's hit gets no source, however far down", () => {
    const events: GameEvent[] = [
      { type: "damage", sourceId: "hidden", targetId: "u1", amount: 2, combat: false },
      { type: "destroyed", instanceId: "u1" } as unknown as GameEvent,
      { type: "healed", targetId: "u2", amount: 1 } as unknown as GameEvent,
      hit("u2"),
    ];
    const plan = causePlan(events, [{}, { parent: 0, depth: 1 }, { parent: 1, depth: 2 }, { sourceId: "s", parent: 1, depth: 2 }]);
    expect(plan?.nodes.slice(0, 3), "nor is the Unit it killed blamed").toEqual([null, null, null]);
    expect(plan?.nodes[3], "a readable card under it is still a cause, at the top").toMatchObject({ actor: "s", level: 0 });
  });
});
