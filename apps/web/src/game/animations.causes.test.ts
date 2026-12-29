// R8519000–R8519003 through the runner: the recorded scenarios of e2e/fixtures/legibility/ (#8518) planned
// and played as the client plays them, beat by beat.

import type { GameEvent } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { baseView, unit, withEvents } from "../test/fixtures.ts";
import { legibilityBatch, playBatch, type LegibilityBatch } from "../test/legibilityClip.ts";
import { MIN_ENTRY_MS, createAnimationQueue, planEntries, type AnimationEntry } from "./animations.ts";
import { CAUSE_BEAT_MS, CAUSE_FLOOR_MS, CHAIN_LONG_CAUSES, causePlan, isCauseBeat, type EventCause } from "./causes.ts";

const SCENARIOS = ["joggs-box", "death-chain", "worst-2"] as const;
const BOX = "classicplus-047";
const CASTS = 16;

const beatsOf = (entries: readonly AnimationEntry[]): AnimationEntry[] => entries.filter((entry) => entry.beat !== undefined);

/** The time a cause has had on screen by the end of its beat: its entry's, or what its own play gave it before. */
function shownMs(entries: readonly AnimationEntry[], beat: AnimationEntry): number {
  let ms = beat.durationMs;
  for (let i = entries.indexOf(beat) - 1; i >= 0; i -= 1) {
    const entry = entries[i];
    if (entry === undefined || entry.beat !== undefined) break;
    ms += entry.durationMs;
  }
  return ms;
}

describe("R8519000 a batch plays each cause, then its effects", () => {
  it.each([0.25, 1, 3])("R8519000 a Radiant Jogg's Box plans 16 cause beats in order, each at least the floor, at speed %s", (speed) => {
    const batch = legibilityBatch("joggs-box");
    const { entries } = playBatch(batch, { speed });
    const casts = entries.filter((entry) => entry.cast !== undefined);
    const box = batch.fresh.findIndex((event) => event.type === "cardPlayed" && event.defId === BOX);
    const played = batch.fresh.slice(box + 1).flatMap((event) => (event.type === "cardPlayed" ? [event.defId] : []));
    expect(casts).toHaveLength(CASTS);
    expect(casts.map((entry) => entry.cause?.defId ?? "hidden")).toEqual(played);
    expect(casts.map((entry) => entry.cast)).toEqual(played.map((_, i) => ({ by: expect.any(String) as string, ordinal: i + 1, total: CASTS })));
    for (const entry of casts) {
      expect(entry.beat, "a cast is its own beat").toBeDefined();
      expect(entry.durationMs).toBeGreaterThanOrEqual(CAUSE_FLOOR_MS);
    }
    const first = beatsOf(entries)[0];
    expect(first?.cause?.defId, "the Box comes before the first card it casts").toBe(BOX);
  });

  it("R8519000 a beat keeps its minimum after the burst budget squeezes its effects", () => {
    const { entries } = playBatch(legibilityBatch("worst-2"));
    const casts = entries.filter((entry) => entry.cast !== undefined);
    expect(casts.length).toBeGreaterThan(CHAIN_LONG_CAUSES);
    for (const entry of casts) expect(entry.durationMs).toBeGreaterThanOrEqual(CAUSE_FLOOR_MS);
    expect(entries.some((entry) => entry.durationMs === MIN_ENTRY_MS), "the squeeze reached the effects").toBe(true);
  });

  it("R8519000 every cause of a death chain has had its beat by the time its first effect plays", () => {
    const { entries } = playBatch(legibilityBatch("death-chain"));
    const beats = beatsOf(entries);
    expect(beats.length).toBeGreaterThan(1);
    for (const beat of beats) expect(shownMs(entries, beat)).toBeGreaterThanOrEqual(CAUSE_BEAT_MS);
  });

  it("R8519000 a plain attack's kill counts the lunge as its cause's time", () => {
    const view = baseView();
    const [mine, theirs] = [unit("p1", { instanceId: "a" }), unit("p2", { instanceId: "b" })];
    const board = { ...view, you: { ...view.you, units: [mine, ...view.you.units.slice(1)] }, opponent: { ...view.opponent, units: [theirs, ...view.opponent.units.slice(1)] } };
    const events: GameEvent[] = [
      { type: "attackDeclared", attackerId: "a", targetId: "b", forced: false },
      { type: "damage", sourceId: "a", targetId: "b", amount: 3, combat: true },
    ];
    const causes: EventCause[] = [{}, { sourceId: "a", parent: 0, depth: 1 }];
    const batch: LegibilityBatch = { before: board, after: withEvents(board, events), fresh: events, causes };
    const { entries } = playBatch(batch);
    const lunge = entries.find((entry) => entry.type === "attackDeclared");
    const beat = entries.find(isCauseBeat);
    expect(beat?.cause?.at).toBe("card-a");
    expect((lunge?.durationMs ?? 0) + (beat?.durationMs ?? 0)).toBe(CAUSE_BEAT_MS);
  });

  it("R8519000 events with no causes plan exactly as before", () => {
    for (const name of SCENARIOS) {
      const batch = legibilityBatch(name);
      const without = playBatch(batch, { causes: false }).entries;
      const roots = playBatch({ ...batch, causes: batch.fresh.map(() => ({})) }).entries;
      expect(without.some((entry) => entry.beat !== undefined || entry.cause !== undefined || entry.merged !== undefined)).toBe(false);
      expect(roots, `${name}: causes that name nothing change nothing`).toEqual(without);
      expect(planEntries(batch.fresh, batch.before, false).map((entry) => entry.type).filter((type) => without.some((entry) => entry.type === type))).toEqual(without.map((entry) => entry.type));
    }
  });

  it("R8519000 a fight played against a clock marks its causes and waits for none", () => {
    const batch = legibilityBatch("death-chain");
    const queue = createAnimationQueue({ reducedMotion: false, schedule: () => undefined, maxBatchMs: 1_000 });
    const seen: AnimationEntry[] = [];
    queue.subscribeSignals((signal) => {
      if (signal.kind === "drain") seen.push(...signal.entries);
    });
    queue.enqueue(batch.fresh, batch.before, { causes: batch.causes, latest: batch.after });
    queue.drain();
    expect(beatsOf(seen)).toEqual([]);
    expect(seen.some((entry) => entry.cause !== undefined)).toBe(true);
  });
});

describe("R8519002 nesting and long chains", () => {
  it("R8519002 a Death that triggers a Death nests, the child's beat smaller", () => {
    const beats = beatsOf(playBatch(legibilityBatch("death-chain")).entries).flatMap((entry) => entry.cause ?? []);
    expect(beats.map((cause) => cause.level)).toEqual([0, 1, 2]);
    const scales = beats.map((cause) => cause.scale);
    expect(scales).toEqual([...scales].sort((a, b) => b - a));
    expect(new Set(scales).size).toBe(scales.length);
  });

  it("R8519002 a long chain shortens its beats to the floor, skips no cause and merges repeats with a count", () => {
    const batch = legibilityBatch("worst-2");
    const { entries } = playBatch(batch);
    const casts = entries.filter((entry) => entry.cast !== undefined).map((entry) => entry.durationMs);
    expect(casts[0]).toBe(CAUSE_BEAT_MS);
    expect(casts.at(-1)).toBe(CAUSE_FLOOR_MS);
    expect(casts).toEqual([...casts].sort((a, b) => b - a));
    const plan = causePlan(batch.fresh, batch.causes);
    expect(plan?.long).toBe(true);
    const opened = new Set(beatsOf(entries).map((entry) => entry.cause?.key));
    for (const entry of entries) if (entry.cause !== undefined) expect(opened.has(entry.cause.key), entry.cause.key).toBe(true);
    // Every event the batch holds still plays, in order, whatever was merged.
    const events = playBatch(batch).signals.flatMap((signal) => (signal.kind === "start" || signal.kind === "still" || signal.kind === "pass" ? signal.entry.events : []));
    expect(events).toEqual(batch.fresh);
    const merged = ["worst-1", "worst-2", "worst-3"].flatMap((name) => playBatch(legibilityBatch(name)).entries.filter((entry) => entry.merged !== undefined));
    expect(merged.length).toBeGreaterThan(0);
    for (const entry of merged) expect(entry.merged?.count).toBe(entry.events.length);
  });
});

describe("R8519003 reduced motion", () => {
  it.each(SCENARIOS)("R8519003 under reduced motion only the beats hold, each naming its targets: %s", (name) => {
    const batch = legibilityBatch(name);
    const { entries, signals } = playBatch(batch, { reduced: true });
    const moving = playBatch(batch).entries;
    expect(entries.length).toBeGreaterThan(0);
    for (const entry of entries) {
      expect(entry.beat, `a timed ${entry.type}`).toBeDefined();
      expect(entry.durationMs).toBeGreaterThanOrEqual(CAUSE_FLOOR_MS);
      if (entry.cause === undefined) throw new Error("a beat with no cause");
      const { key } = entry.cause;
      const reached = moving.flatMap((other) => (other.cause?.key === key && other.beat === undefined ? other.cause.targets : []));
      expect(entry.cause.targets).toEqual(expect.arrayContaining(reached));
    }
    expect(new Set(entries.map((entry) => entry.cause?.key))).toEqual(new Set(moving.flatMap((entry) => entry.cause?.key ?? [])));
    expect(signals.some((signal) => signal.kind === "still"), "the effects take no time").toBe(true);
  });

  it("R8519003 a batch with no causes still drains synchronously", () => {
    const { entries, queue } = playBatch(legibilityBatch("joggs-box"), { reduced: true, causes: false });
    expect(entries).toEqual([]);
    expect(queue.idle()).toBe(true);
  });
});
