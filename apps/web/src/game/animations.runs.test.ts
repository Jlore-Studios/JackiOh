// The runner's issue-#124 entries (game/animations.ts over game/runs.ts).

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { baseView, card, emptySide, unit } from "../test/fixtures.ts";
import {
  ANIMATIONS,
  CAST_ENTRY_MS,
  HIDDEN_ID,
  SWEEP_MS,
  WAVE_MIN,
  ZONE_IMPACT_MS,
  createAnimationQueue,
  pileTestid,
  planEntries,
  sameCard,
  type AnimationEntry,
  type AnimationQueueOptions,
} from "./animations.ts";
import { testid } from "./contract.ts";

function pileView(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      libraryCount: 12,
      graveyard: [card({ instanceId: "g1" }), card({ instanceId: "g2" })],
      units: [unit("p1", { instanceId: "y1" }), unit("p1", { instanceId: "y2" }), null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 4 },
      units: [unit("p2", { instanceId: "e1" }), unit("p2", { instanceId: "e2" }), null, null, null],
    }),
  });
}

function degraded(id: string): GameEvent {
  return { type: "degraded", instanceId: id, defId: "core-003", change: { kind: "cost", delta: -1 } };
}

function hit(targetId: string): GameEvent {
  return { type: "damage", sourceId: "spell", targetId, amount: 2, combat: false };
}

describe("planEntries whole-pile impacts", () => {
  it("plays a run that reaches every card of a pile as one zone entry on that pile", () => {
    const view = pileView();
    const entries = planEntries([degraded("g1"), degraded("g2")], view, false);
    expect(entries).toHaveLength(1);
    const entry = entries[0];
    expect(entry?.zone).toEqual({ side: "you", pile: "graveyard", count: 2, events: 2 });
    expect(entry?.durationMs).toBe(ZONE_IMPACT_MS);
    expect(entry?.frames.get("graveyard-you")).toBe("degraded");
  });

  it("still plays one entry per card when the effect names a number of them", () => {
    const view = pileView();
    const entries = planEntries([degraded("g1")], view, false);
    expect(entries).toHaveLength(1);
    expect(entries[0]?.zone).toBe(undefined);
  });
});

describe("planEntries sweeps", () => {
  it("plays a run that sweeps a side as one entry carrying the sweep", () => {
    const view = pileView();
    const entries = planEntries([hit("e1"), hit("e2")], view, false);
    expect(entries).toHaveLength(1);
    expect(entries[0]?.sweep).toEqual({ tone: "damage", sides: ["opponent"], sourceId: "spell" });
    expect(entries[0]?.durationMs).toBe(SWEEP_MS);
  });
});

describe("planEntries casts", () => {
  const box = { type: "cardPlayed", player: "p1", instanceId: "box", defId: "classicplus-047", costPaid: 8 } as const;
  const announce = (id: string): GameEvent => ({ type: "cardAnnounced", player: "p1", instanceId: id, defId: "core-010", cardType: "Spell", costPaid: 0, targets: [] });
  const cast = (id: string): GameEvent => ({ type: "cardPlayed", player: "p1", instanceId: id, defId: "core-010", costPaid: 0 });
  const done = (id: string): GameEvent => ({ type: "cardResolved", player: "p1", instanceId: id, defId: "core-010", permanent: false, costPaid: 0 });

  it("holds each cast of a burst up with its announce, naming the caster and the ordinal", () => {
    const view = pileView();
    const entries = planEntries([box, announce("c1"), cast("c1"), done("c1"), announce("c2"), cast("c2"), done("c2")], view, false);
    const casts = entries.filter((entry) => entry.cast !== undefined);
    expect(casts).toHaveLength(2);
    expect(casts[0]?.cast).toEqual({ by: "classicplus-047", ordinal: 1 });
    expect(casts[1]?.cast).toEqual({ by: "classicplus-047", ordinal: 2 });
    expect(casts[0]?.durationMs).toBe(CAST_ENTRY_MS);
    expect(casts[0]?.events.map((event) => event.type)).toEqual(["cardAnnounced", "cardPlayed"]);
  });

  it("marks a cast's own card where the board draws it and, for a Unit, the zone it lands in", () => {
    const view = pileView();
    const lands: GameEvent = { type: "summoned", player: "p1", instanceId: "y1", defId: "core-010", row: "units", lane: 4 };
    const entries = planEntries([box, announce("y1"), cast("y1"), lands], view, false);
    const made = entries.find((entry) => entry.cast !== undefined);
    expect(made?.events.map((event) => event.type)).toEqual(["cardAnnounced", "cardPlayed", "summoned"]);
    expect([...(made?.frames ?? [])]).toEqual([
      [testid.card("y1"), "cardPlayed"],
      [testid.zone("you", "units", 4), "summoned"],
    ]);
  });
});

describe("planEntries frames", () => {
  it("marks the pile a card the board does not draw lies in", () => {
    const [entry] = planEntries([degraded("g1")], pileView(), false);
    expect([...(entry?.frames ?? [])]).toEqual([["graveyard-you", "degraded"]]);
  });

  it("names each pile's own element", () => {
    for (const side of ["you", "opponent"] as const) {
      expect(pileTestid({ side, pile: "library" })).toBe(`library-${side}`);
      expect(pileTestid({ side, pile: "graveyard" })).toBe(`graveyard-${side}`);
      expect(pileTestid({ side, pile: "exile" })).toBe(`exile-${side}`);
    }
  });

  it("R97 two ids may name one card when they are the same or either is hidden", () => {
    expect(sameCard("c1", "c1")).toBe(true);
    expect(sameCard("c1", HIDDEN_ID)).toBe(true);
    expect(sameCard(HIDDEN_ID, "c1")).toBe(true);
    expect(sameCard("c1", "c2")).toBe(false);
  });

  it("R83 a Unit that dies and comes back is two entries: only a play is one with its landing", () => {
    const died: GameEvent = { type: "destroyed", instanceId: "y1", defId: "core-004", owner: "p1", controller: "p1", attack: 3, maxHealth: 3, killerId: "e1" };
    const back: GameEvent = { type: "summoned", player: "p1", instanceId: "y1", defId: "core-004", row: "units", lane: 1 };
    expect(planEntries([died, back], pileView(), false).map((entry) => entry.type)).toEqual(["destroyed", "summoned"]);
  });
});

describe("planEntries reduced motion", () => {
  it("zeroes the new entries' durations too", () => {
    const view = pileView();
    const entries = planEntries([degraded("g1"), degraded("g2"), hit("e1"), hit("e2")], view, true);
    expect(entries.map((entry) => entry.durationMs)).toEqual([0, 0]);
  });
});

describe("createAnimationQueue budgets", () => {
  function fakeClock() {
    const calls: { ms: number; run: () => void }[] = [];
    return {
      calls,
      schedule: vi.fn((fn: () => void, ms: number) => {
        calls.push({ ms, run: fn });
      }),
      flush(): void {
        let guard = 0;
        while (calls.length > 0) {
          guard += 1;
          expect(guard).toBeLessThan(100_000);
          calls.shift()?.run();
        }
      },
    };
  }

  it("holds a spell cast no board element marks for its full entry", () => {
    const view = pileView();
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false });
    const box = { type: "cardPlayed", player: "p1", instanceId: "box", defId: "classicplus-047", costPaid: 8 } as const;
    const announce = (id: string): GameEvent => ({ type: "cardAnnounced", player: "p1", instanceId: id, defId: "core-010", cardType: "Spell", costPaid: 0, targets: [] });
    const spell = (id: string): GameEvent => ({ type: "cardPlayed", player: "p1", instanceId: id, defId: "core-010", costPaid: 0 });
    queue.enqueue([box, announce("c1"), spell("c1")], view);
    // The box's own play is in flight first; run it out to reach the cast.
    clock.calls.shift()?.run();
    const flight = queue.inFlight();
    expect(flight?.cast).toEqual({ by: "classicplus-047", ordinal: 1 });
    expect(flight?.durationMs).toBe(CAST_ENTRY_MS);
    // The cast card is fresh off no hand, so no board element marks it and `frames` is empty; the showcase
    // names the card instead. Game.tsx still renders its `animation-queue[data-animating]` sentinel while
    // any entry is in flight, so `cy.settled()` waits out the hold.
    expect(flight?.frames.size).toBe(0);
    expect(queue.idle()).toBe(false);
    clock.flush();
    const scheduled = clock.schedule.mock.calls.map((call) => Number(call[1]));
    expect(scheduled).toContain(CAST_ENTRY_MS);
    expect(queue.idle()).toBe(true);
  });

  it("keeps a zone impact's and a sweep's time while squeezing the rest", () => {
    const view = pileView();
    const clock = fakeClock();
    const queue = createAnimationQueue({ schedule: clock.schedule, reducedMotion: false, burstBudgetMs: 300 });
    const filler: GameEvent[] = [];
    for (let k = 0; k < 12; k += 1) filler.push({ type: "manaChanged", player: "p1", current: 1, max: 4 });
    queue.enqueue([...filler.slice(0, 6), degraded("g1"), degraded("g2"), hit("e1"), hit("e2"), ...filler.slice(6)], view);
    clock.flush();
    const scheduled = clock.schedule.mock.calls.map((call) => Number(call[1]));
    expect(scheduled).toContain(ZONE_IMPACT_MS);
    expect(scheduled).toContain(SWEEP_MS);
    expect(queue.idle()).toBe(true);
  });
});

describe("R10186000 several copies of one card land as one and then a wave", () => {
  const COPY_MS = ANIMATIONS.summoned.durationMs;
  type Summoned = Extract<GameEvent, { type: "summoned" }>;
  const copy = (n: number, over: Partial<Summoned> = {}): Summoned => ({
    type: "summoned",
    player: "p2",
    instanceId: `t${String(n)}`,
    defId: "core-004",
    row: "units",
    lane: n,
    sourceId: "maker",
    ...over,
  });
  const marker = (): GameEvent => ({ type: "hookResolving", hook: "cry", sourceId: "maker", defId: "core-001", controller: "p2" });
  const empty = (): PlayerView => baseView({ opponent: emptySide("p2") });

  /** The entries the queue starts for `events`, as the board feeds it. */
  function started(events: readonly GameEvent[], options: Partial<AnimationQueueOptions> = {}): AnimationEntry[] {
    const timers: (() => void)[] = [];
    const queue = createAnimationQueue({ schedule: (fn) => timers.push(fn), reducedMotion: false, ...options });
    const out: AnimationEntry[] = [];
    queue.subscribeSignals((signal) => {
      if (signal.kind === "start" || signal.kind === "still") out.push(signal.entry);
    });
    queue.enqueue(events, empty());
    for (let fire = timers.shift(); fire !== undefined; fire = timers.shift()) fire();
    return out;
  }
  const waves = (entries: readonly AnimationEntry[]): (number | undefined)[] => entries.map((entry) => entry.wave?.count);

  it("R10186000 three copies land as one and then a wave", () => {
    expect(WAVE_MIN).toBe(3);
    for (const count of [3, 5]) {
      const events = Array.from({ length: count }, (_, i) => copy(i + 1));
      const entries = started(events);
      expect(waves(entries)).toEqual([undefined, count - 1]);
      expect(entries.map((entry) => entry.durationMs)).toEqual([COPY_MS, COPY_MS]);
      expect(entries[1]?.wave?.zones).toEqual(events.slice(1).map((event) => testid.zone("opponent", "units", event.lane)));
      expect([...(entries[1]?.frames.keys() ?? [])]).toEqual(entries[1]?.wave?.zones);
    }
  });

  it("R10186000 two copies, other sources, hidden cards and Legendaries stay apart", () => {
    const apart: [string, GameEvent[], Partial<AnimationQueueOptions>?][] = [
      ["two copies", [copy(1), copy(2)]],
      ["another source", [copy(1), copy(2), copy(3, { sourceId: "other" })]],
      ["no source", [1, 2, 3].map((n) => copy(n, { sourceId: undefined }))],
      ["another card", [copy(1), copy(2), copy(3, { defId: "core-008" })]],
      ["another player", [copy(1), copy(2), copy(3, { player: "p1" })]],
      ["a lane twice", [copy(1), copy(2), copy(3, { lane: 2 })]],
      ["hidden cards", [1, 2, 3].map((n) => copy(n, { instanceId: HIDDEN_ID, defId: HIDDEN_ID }))],
      ["the backrow", [1, 2, 3].map((n) => copy(n, { row: "backrow" }))],
      ["another event between", [copy(1), copy(2), { type: "healed", targetId: "hero-p1", amount: 2 }, copy(3)]],
      ["a Legendary", [copy(1), copy(2), copy(3)], { entranceOf: () => ({ type: "Unit", rarity: "Legendary" }) }],
      ["a Mythic", [copy(1), copy(2), copy(3)], { entranceOf: () => ({ type: "Unit", rarity: "Mythic" }) }],
    ];
    for (const [why, events, options] of apart) {
      expect(waves(started(events, options)).filter((count) => count !== undefined), why).toEqual([]);
    }
    expect(waves(started([copy(1), copy(2), copy(3)], { entranceOf: () => ({ type: "Unit", rarity: "Common" }) }))).toEqual([undefined, 2]);
  });

  it("R10186000 the wave keeps the event order and the last stand-ins", () => {
    const events: GameEvent[] = [copy(1), copy(2), marker(), copy(3), ...["t1", "t2", "t3"].map((attackerId): GameEvent => ({ type: "attackDeclared", attackerId, targetId: "hero-p1", forced: true }))];
    const landedOf = (event: { instanceId: string }) => unit("p2", { instanceId: event.instanceId, defId: "core-004" });
    const entries = started(events, { landedOf });
    expect(entries.flatMap((entry) => entry.events)).toEqual(events);
    expect(entries.map((entry) => entry.wave?.count)).toEqual([undefined, 2, undefined, undefined, undefined]);
    // The first attack after the wave is drawn over a board that holds all three (#8515).
    expect(entries[2]?.view.opponent.units.map((held) => held?.instanceId ?? null)).toEqual(["t1", "t2", "t3", null, null]);
    const apart = planEntries(events, empty(), false, undefined, undefined, undefined, landedOf);
    const last = apart.find((entry) => entry.events.some((event) => event.type === "summoned" && event.instanceId === "t3"));
    expect(entries[1]?.landed).toEqual(last?.landed);
    expect(entries[1]?.view).toEqual(last?.view);
  });

  it("R10186000 the wave slams once, and its anticipation and shake are one landing's", () => {
    const entries = started([copy(1), copy(2), copy(3)], { slamOf: () => "huge" });
    expect(entries.map((entry) => entry.slam?.instanceId)).toEqual(["t1", "t2"]);
  });

  it("R10186000 reduced motion gives a wave no time, and a fight against a clock makes none", () => {
    const still = started([copy(1), copy(2), copy(3)], { reducedMotion: true });
    expect(still.every((entry) => entry.durationMs === 0 && entry.wave === undefined)).toBe(true);
    expect(waves(started([copy(1), copy(2), copy(3)], { maxBatchMs: 5_000 })).filter((count) => count !== undefined)).toEqual([]);
  });
});
